#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# ─────────────────────────────────────────────────────────────────────────────
# ssp_test.sh — the test stack, compose project ssp_test on beonedge (DEP-10).
#
# Run it from the operator's machine. It copies itself, the compose file, the
# admin-table SQL and a copy of the live paths.json to the test folder on the
# server, then runs the same script there (--on-server) over SSH:
#
#   ssp_test.sh up VERSION         start on ssp-app:VERSION and ssp-worker:VERSION
#   ssp_test.sh seed-move VERSION  a stand-in for the live app data, to rehearse the move
#   ssp_test.sh down [--volumes]   stop it; --volumes also deletes its data
#   ssp_test.sh status             containers, version, health, registration, hold
#   ssp_test.sh logs [SERVICE]     the last 200 lines of postgres, app or worker
#   ssp_test.sh load BUNDLE_DIR    ship an export's app and worker images, load them
#   ssp_test.sh admin-password     a new test admin password, kept on the server only
#   ssp_test.sh old-copies [--remove]
#                                  what a deploy would remove of the rehearsal's old
#                                  copies (DEP-13); --remove removes them
#   ssp_test.sh drive [--file F]... [--] ARGS
#                                  tools/teststack/driver.py ARGS inside ssp-test-worker
#
# Its market data folders sit under $ROOT/data_home, where the app mounts them
# as the live app mounts /srv/data/STRATEGY_SPACE's (DEP-12). Each up makes them,
# or moves them from $ROOT/rehearsal/app_data with the deploy's own code
# (_ssp_data_home.sh), and seed-move fills that folder from the test volume's
# market/ and registry/, so the move is rehearsed on the test's own data.
#
# What it never does: touch the live project strategy_space, its containers,
# volumes, .env or paths.json (the copy here is read for the archive and SPAN
# paths, the uid and the dump folder, and nothing writes it back; of the .env
# only the worker's two limits are read, DEP-11), copy market
# data off the server, listen beyond 127.0.0.1, or run sudo. Every docker
# command names the project ssp_test, an ssp-test-* container or an image tag.
# ─────────────────────────────────────────────────────────────────────────────
set -euo pipefail

HOST="${SSP_TEST_HOST:-beonedge}"
ROOT=/srv/backup/STRATEGY_SPACE/test
PROJECT=ssp_test
COMPOSE_NAME=compose.ssp_test.yml
ENV_FILE="$ROOT/env/ssp_test.env"
PASSWORD_FILE="$ROOT/env/admin_password"
HEALTH_URL=http://127.0.0.1:47460/health
PORTS='( sport = :47460 or sport = :47462 )'
INIT_CONTAINER=ssp-test-app-init
DATA_HOME="$ROOT/data_home"
MOVE_FROM="$ROOT/rehearsal/app_data"
LIMIT_KEYS=(SSP_WORKER_CPU_SECONDS SSP_WORKER_WALL_SECONDS)
ADMIN_TABLES=(brokerage_plans charge_rates market_sessions lot_sizes
              exchange_holidays risk_free_rates market_events settings)
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

die() { printf 'ssp_test: %s\n' "$*" >&2; exit 1; }
warn() { printf 'ssp_test: %s\n' "$*" >&2; }
say() { printf '   %s\n' "$*"; }
ok() { say "$@"; }
info() { say "$@"; }
docker_bin() { printf 'docker\n'; }
usage() {
    sed -n '/^#   ssp_test.sh up/,/driver.py ARGS inside/p' "${BASH_SOURCE[0]}" | sed 's/^#//' >&2
    exit 2
}

# ── on the operator's machine ───────────────────────────────────────────────

on_server() {
    ssh -o BatchMode=yes "$HOST" "$(printf '%q ' "$ROOT/ssp_test.sh" --on-server "$@")"
}

sync_files() {
    tar -c --transform 's,^paths\.json$,live-paths.json,' \
        -C "$HERE" ssp_test.sh "$COMPOSE_NAME" gate.jq pg_hba.conf admin_tables_before.sql admin_tables_after.sql \
        -C "$HERE/../strategy_space" paths.json \
        -C "$HERE/../_shared" _ssp_data_home.sh \
        | ssh -o BatchMode=yes "$HOST" "mkdir -p -m 750 $ROOT && tar -x -C $ROOT && chmod 644 $ROOT/pg_hba.conf"
}

# A bundle's tag may already name an image on the box, and the live stack may
# be running it. Loading another image under that tag would move the live tag,
# so a tag that exists is loaded only when it is the very same image.
local_load() {
    local bundle="${1:?usage: load BUNDLE_DIR}" manifest version key tag archive sha digest state
    manifest="$bundle/manifest.json"
    [[ -f "$manifest" ]] || die "no manifest.json in $bundle"
    version="$(jq -er .version "$manifest")"
    [[ "$version" =~ ^[0-9A-Za-z][0-9A-Za-z._-]*$ ]] || die "the bundle's version is not a plain tag: $version"
    (cd "$bundle" && sha256sum --quiet -c checksums.sha256) || die "$bundle fails its checksums"
    sync_files
    for key in app worker; do
        tag="$(jq -er --arg k "$key" '.images[$k].tag' "$manifest")"
        archive="$(jq -er --arg k "$key" '.images[$k].archive' "$manifest")"
        sha="$(jq -er --arg k "$key" '.images[$k].sha256' "$manifest")"
        digest="$(tar -xzOf "$bundle/$archive" index.json | jq -er '.manifests[0].digest')"
        state="$(on_server image-state "$tag" "$digest")" || die "could not ask $HOST about $tag"
        case "$state" in
            same) say "$tag is already loaded as ${digest:7:12}"; continue ;;
            absent) ;;
            *) die "$tag names another image on $HOST: refusing to move that tag" ;;
        esac
        say "shipping $archive ($(du -h "$bundle/$archive" | cut -f1)) to $ROOT/images/$version"
        ssh -o BatchMode=yes "$HOST" \
            "mkdir -p -m 750 $ROOT/images/$version && cat > $ROOT/images/$version/$key.tar.gz" \
            < "$bundle/$archive"
        on_server load-image "$tag" "$version/$key.tar.gz" "$sha" "$digest"
    done
    say "start it with: $0 up $version"
}

local_drive() {
    local driver_dir file
    driver_dir="$(cd "$HERE/../../../tools/teststack" && pwd)"
    local parts=(-C "$driver_dir" driver.py)
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --file)
                file="${2:?--file needs a path}"
                [[ -f "$file" ]] || die "no file $file"
                parts+=(-C "$(cd "$(dirname "$file")" && pwd)" "$(basename "$file")")
                shift 2 ;;
            --) shift; break ;;
            *) break ;;
        esac
    done
    sync_files
    tar -c "${parts[@]}" | on_server drive "$@"
}

local_main() {
    local command="${1:-}"
    [[ $# -gt 0 ]] && shift
    case "$command" in
        up|seed-move) [[ $# -eq 1 ]] || usage; sync_files; on_server "$command" "$1" ;;
        down|status|logs|admin-password|old-copies) sync_files; on_server "$command" "$@" ;;
        load) [[ $# -eq 1 ]] || usage; local_load "$1" ;;
        drive) local_drive "$@" ;;
        *) usage ;;
    esac
}

# ── on the server ───────────────────────────────────────────────────────────

live_paths() {
    local contract="$ROOT/live-paths.json"
    SSP_ARCHIVE_ROOT="$(jq -er .data.archive_root "$contract")"
    SSP_SPAN_ROOT="$(jq -er .data.span_root "$contract")"
    SSP_UID="$(jq -er .data.uid "$contract")"
    DUMP_DIR="$(jq -er .database.dump_dir "$contract")"
    SSP_VERSION="$(cat "$ROOT/version" 2>/dev/null || printf 'none')"
    SSP_MARKET_ROOT="$DATA_HOME/market"
    SSP_REGISTRY_ROOT="$DATA_HOME/registry"
    SSP_LOTS_ROOT="$DATA_HOME/lots"
    export SSP_ARCHIVE_ROOT SSP_SPAN_ROOT SSP_UID SSP_VERSION \
        SSP_MARKET_ROOT SSP_REGISTRY_ROOT SSP_LOTS_ROOT
    P=([data_app]="$MOVE_FROM" [data_uid]="$SSP_UID" [data_market]="$SSP_MARKET_ROOT"
       [data_registry]="$SSP_REGISTRY_ROOT" [data_lots]="$SSP_LOTS_ROOT")
}

compose() {
    [[ -f "$ENV_FILE" ]] || die "no $ENV_FILE yet: run up first"
    docker compose -p "$PROJECT" -f "$ROOT/$COMPOSE_NAME" --env-file "$ENV_FILE" "$@"
}

psql_test() {
    docker exec -i ssp-test-postgres \
        sh -c 'psql -X -q -At -v ON_ERROR_STOP=1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" "$@"' psql "$@"
}

# The secrets are made here, once, and never leave the folder: the database
# owner's password and the seeded admin's. Letters and digits only, since the
# database password sits inside a URL.
ensure_env() {
    install -d -m 700 "$ROOT/env"
    [[ -f "$ENV_FILE" ]] && return 0
    local database admin
    database="$(openssl rand -hex 24)"
    admin="$(openssl rand -hex 24)"
    (
        umask 077
        printf '%s\n' \
            "POSTGRES_USER=ssp_test" "POSTGRES_PASSWORD=$database" "POSTGRES_DB=ssp_test" \
            "SSP_DATABASE_URL=postgres://ssp_test:$database@127.0.0.1:47462/ssp_test" \
            "SSP_ADMIN_USERNAME=ssp-test-admin" "SSP_ADMIN_PASSWORD=$admin" \
            "SSP_DEV_ACCESS_EMAIL=test@ssp-test.local" > "$ENV_FILE.new"
    )
    mv -- "$ENV_FILE.new" "$ENV_FILE"
    say "made $ENV_FILE (mode 600)"
}

set_env() {
    local key="$1" value="$2"
    (
        umask 077
        grep -v "^${key}=" "$ENV_FILE" > "$ENV_FILE.new" || true
        [[ -z "$value" ]] || printf '%s=%s\n' "$key" "$value" >> "$ENV_FILE.new"
    )
    mv -- "$ENV_FILE.new" "$ENV_FILE"
}

# The only values read from the live .env (DEP-11, the operator's answer of
# 2026-11-30): the worker's CPU and wall-clock seconds per analysis, so a test
# analysis stops where a live one does. Each is whole seconds or unset, and
# one unset on live stays unset here, the worker's default.
copy_worker_limits() {
    local live key value
    live="$(jq -er .vps.env_file "$ROOT/live-paths.json")"
    [[ -r "$live" ]] || die "cannot read the live env file for the worker's limits"
    for key in "${LIMIT_KEYS[@]}"; do
        value="$(sed -n "s/^${key}=//p" "$live" | tail -n 1 | tr -d "\"' \r")"
        [[ -z "$value" || "$value" =~ ^[0-9]+$ ]] || die "the live $key is not whole seconds"
        set_env "$key" "$value"
    done
}

# The gate between this file and the box: compose's own reading of the file,
# checked for every name, port, mount and cap that keeps it off the live
# stack. Only the problems are printed, never the configuration or jq's
# errors (both can hold the secrets).
gate() {
    local problems
    problems="$(compose config --format json | jq -r --arg archive "$SSP_ARCHIVE_ROOT" \
        --arg span "$SSP_SPAN_ROOT" --arg hba "$ROOT/pg_hba.conf" --arg market "$SSP_MARKET_ROOT" \
        --arg registry "$SSP_REGISTRY_ROOT" --arg lots "$SSP_LOTS_ROOT" -f "$ROOT/gate.jq" 2>/dev/null)" \
        || die "the gate could not read $COMPOSE_NAME"
    [[ -z "$problems" ]] || die "refusing $COMPOSE_NAME: $problems"
    awk '!/^[[:space:]]*(#|$)/ && $1 != "local" && $NF != "scram-sha-256" { bad = 1 } END { exit bad }' \
        "$ROOT/pg_hba.conf" || die "refusing pg_hba.conf: a network line without scram-sha-256"
}

# What Postgres itself reads, not only the file: no network line may skip the
# password. A changed pg_hba.conf needs a new container, since the bind mount
# keeps the file it was started with.
hba_in_force() {
    [[ "$(psql_test <<<"select count(*) from pg_hba_file_rules where type <> 'local' and auth_method <> 'scram-sha-256'")" == 0 ]] \
        || die "ssp-test-postgres reads a network rule without a password"
}

check_ports() {
    [[ -z "$(docker ps -q --filter "label=com.docker.compose.project=$PROJECT")" ]] || return 0
    if ss -ltnH "$PORTS" | grep -q .; then
        die "127.0.0.1:47460 or :47462 is held by something that is not ssp_test"
    fi
}

wait_health() {
    local want="$1" body i
    for ((i = 0; i < 90; i++)); do
        if body="$(curl -fsS --max-time 5 "$HEALTH_URL" 2>/dev/null)"; then
            case "$want" in
                db) [[ "$(jq -r .db <<<"$body")" == ok ]] && return 0 ;;
                ok) [[ "$(jq -r '.status + " " + .db' <<<"$body")" == "ok ok" ]] && return 0 ;;
            esac
        fi
        sleep 2
    done
    return 1
}

initialised() {
    [[ "$(psql_test <<<"select to_regclass('public.settings') is not null")" == t ]] || return 1
    [[ "$(psql_test <<<"select count(*) from public.settings where key = 'market_hours_hold'")" == 1 ]]
}

# The first start runs the app once with no archive, so it migrates the
# database and seeds the test admin but starts no job runner. The runner
# claims within a second of starting, so the hold must be in the settings
# before it first runs, or the registration would start during the session.
initialise() {
    say "first start: the schema and the test admin, with no job runner"
    compose run -d --no-deps --name "$INIT_CONTAINER" -e SSP_ARCHIVE_DIR= app >/dev/null
    if ! wait_health db; then
        docker logs --tail 40 "$INIT_CONTAINER" >&2 || true
        docker rm -f "$INIT_CONTAINER" >/dev/null
        die "the app did not answer /health on its first start"
    fi
    docker rm -f "$INIT_CONTAINER" >/dev/null
    copy_admin_tables
}

copy_admin_tables() {
    local dump table rows="$ROOT/env/admin_tables.sql"
    local only=()
    trap "rm -f -- '$rows'" EXIT
    trap 'exit 130' INT TERM HUP
    [[ -d "$DUMP_DIR" ]] || die "no dump folder $DUMP_DIR"
    dump="$(find "$DUMP_DIR" -maxdepth 1 -type f -name '*-before-*.dump' -printf '%f\n' | sort | tail -n 1)"
    [[ -n "$dump" ]] || die "no pre-deploy dump (*-before-*.dump) in $DUMP_DIR"
    say "admin tables from $dump"
    for table in "${ADMIN_TABLES[@]}"; do only+=(-t "$table"); done
    (
        umask 077
        docker exec -i ssp-test-postgres pg_restore --data-only --no-owner --no-privileges \
            -f - "${only[@]}" < "$DUMP_DIR/$dump" \
            | sed -e 's/^COPY public\./COPY ssp_import./' > "$rows"
    ) || { rm -f -- "$rows"; die "pg_restore could not read $dump"; }
    cat "$ROOT/admin_tables_before.sql" "$rows" "$ROOT/admin_tables_after.sql" \
        | psql_test --single-transaction | sed '/^$/d; s/^/   /' \
        || { rm -f -- "$rows"; die "the admin tables were not copied"; }
    rm -f -- "$rows"
}

server_up() {
    local version="${1:?usage: up VERSION}" image
    for image in ssp-app ssp-worker; do
        docker image inspect "$image:$version" >/dev/null 2>&1 \
            || die "$image:$version is not on the box: load its bundle first"
    done
    ensure_env
    copy_worker_limits
    SSP_VERSION="$version"
    gate
    docker rm -f "$INIT_CONTAINER" >/dev/null 2>&1 || true
    check_ports
    printf '%s\n' "$version" > "$ROOT/version"
    install -d -m 770 "$DATA_HOME"
    ssp_prepare_data_home "ssp-app:$version" ssp-test-move stop_app \
        || die "the test's market data folders were not made or moved"
    local hba_sum recreate=()
    hba_sum="$(sha256sum "$ROOT/pg_hba.conf" | cut -d' ' -f1)"
    [[ "$(cat "$ROOT/env/pg_hba.sha256" 2>/dev/null)" == "$hba_sum" ]] || recreate=(--force-recreate)
    compose up -d --wait --wait-timeout 180 "${recreate[@]}" postgres
    hba_in_force
    printf '%s\n' "$hba_sum" > "$ROOT/env/pg_hba.sha256"
    initialised || initialise
    compose up -d
    wait_health ok || die "ssp-test-app did not answer ok on $HEALTH_URL"
    server_status
}

stop_app() { compose stop app worker; }

# The rehearsal's old copies in $MOVE_FROM, which up's move marked, asked of with
# the deploy's own code (DEP-13) through the running test image: reported, or
# removed with --remove. No release the test can start reads them, since its
# compose file mounts $DATA_HOME's folders, so no kept release holds them back.
server_old_copies() {
    local mode=report
    case "${1:-}" in
        '') ;;
        --remove) mode=remove ;;
        *) die "usage: old-copies [--remove]" ;;
    esac
    [[ "$SSP_VERSION" != none ]] || die "the test stack has not been started: run up first"
    ssp_remove_old_copies "ssp-app:$SSP_VERSION" ssp-test-old-copy "$mode"
}

# The rehearsal's stand-in for the live app data folder: uid 10001's, mode 750,
# with a copy of the test volume's market/ and registry/, made once with the
# test app and worker stopped. The next up moves them into $DATA_HOME.
server_seed_move() {
    local version="${1:?usage: seed-move VERSION}" parent
    parent="$(dirname "$MOVE_FROM")"
    [[ ! -e "$MOVE_FROM" ]] || die "$MOVE_FROM is there already"
    docker image inspect "ssp-app:$version" >/dev/null 2>&1 || die "ssp-app:$version is not on the box"
    install -d -m 770 "$parent"
    stop_app
    docker run --rm --pull never --name ssp-test-seed-move --network none \
        --user "$SSP_UID:$SSP_UID" --group-add "$(stat -c %g "$parent")" --read-only \
        --cap-drop ALL --security-opt no-new-privileges:true --entrypoint sh \
        --mount type=volume,src=ssp_test_data,dst=/volume,readonly \
        --mount "type=bind,src=$parent,dst=/parent" "ssp-app:$version" -c '
            set -eu
            mkdir -m 750 "/parent/$1"
            cp -a /volume/market /volume/registry "/parent/$1/"
            cd "/parent/$1"
            echo "$(find . -type f | wc -l) files, $(du -sb --apparent-size . | cut -f1) bytes in market/ and registry/"
        ' sh "$(basename "$MOVE_FROM")" | sed "s#^#   $MOVE_FROM: #"
}

server_down() {
    local volumes=()
    case "${1:-}" in
        '') ;;
        --volumes) volumes=(--volumes) ;;
        *) die "usage: down [--volumes]" ;;
    esac
    gate
    docker rm -f "$INIT_CONTAINER" >/dev/null 2>&1 || true
    compose down "${volumes[@]}"
}

server_status() {
    docker ps -a --filter "label=com.docker.compose.project=$PROJECT" \
        --format 'table {{.Names}}\t{{.Image}}\t{{.Status}}'
    say "version: $SSP_VERSION"
    say "health: $(curl -fsS --max-time 5 "$HEALTH_URL" 2>/dev/null || printf 'no answer')"
    docker system df -v | awk '$1 ~ /^ssp_test_/ { print "   volume " $1 ": " $NF }'
    local key
    for key in "${LIMIT_KEYS[@]}"; do
        say "$key: $(sed -n "s/^${key}=//p" "$ENV_FILE" 2>/dev/null | grep . || printf 'unset, the worker default')"
    done
    [[ "$(docker inspect -f '{{.State.Running}}' ssp-test-postgres 2>/dev/null)" == true ]] || return 0
    initialised || { say "not initialised"; return 0; }
    say "hold: $(psql_test <<<"select value from public.settings where key = 'market_hours_hold'")"
    psql_test <<'SQL' | sed 's/^/   registry_check: /'
select status, to_char(created_at at time zone 'Asia/Kolkata', 'YYYY-MM-DD HH24:MI'),
       coalesce(to_char(started_at at time zone 'Asia/Kolkata', 'HH24:MI'), '-'),
       coalesce(to_char(finished_at at time zone 'Asia/Kolkata', 'HH24:MI'), '-')
from public.jobs where kind = 'registry_check' order by created_at desc limit 3
SQL
}

server_admin_password() {
    [[ "$(docker inspect -f '{{.State.Running}}' ssp-test-app 2>/dev/null)" == true ]] \
        || die "ssp-test-app is not running"
    ( umask 077; openssl rand -hex 24 > "$PASSWORD_FILE.new" )
    local errors="$ROOT/env/reset.err"
    if cat "$PASSWORD_FILE.new" "$PASSWORD_FILE.new" \
        | docker exec -i ssp-test-app ssp-app admin reset-password 2>"$errors"; then
        mv -- "$PASSWORD_FILE.new" "$PASSWORD_FILE"
        rm -f -- "$errors"
        say "kept in $PASSWORD_FILE (mode 600)"
    else
        rm -f -- "$PASSWORD_FILE.new"
        local reason
        reason="$(tail -n 1 "$errors" 2>/dev/null)"
        rm -f -- "$errors"
        die "the test admin's password was not reset: $reason"
    fi
}

# The driver and its files arrive as a tar on stdin and are unpacked into a
# folder of this drive's own in the worker's tmpfs, so two drives never meet;
# the password goes in on stdin, so the worker never needs a path to the env
# folder and the password is never an argument.
server_drive() {
    local user dir status=0
    [[ -f "$PASSWORD_FILE" ]] || die "no test admin password yet: run admin-password first"
    user="$(sed -n 's/^SSP_ADMIN_USERNAME=//p' "$ENV_FILE")"
    dir="$(docker exec ssp-test-worker mktemp -d /tmp/ssp-test-drive.XXXXXX)"
    docker exec -i ssp-test-worker tar -x -C "$dir" || status=$?
    if [[ "$status" == 0 ]]; then
        docker exec -i -w "$dir" ssp-test-worker python3 -I driver.py \
            --username "$user" --password-file /dev/stdin "$@" < "$PASSWORD_FILE" || status=$?
    fi
    docker exec ssp-test-worker rm -rf "$dir"
    return "$status"
}

server_image_state() {
    local id
    id="$(docker image inspect -f '{{.Id}}' "$1" 2>/dev/null)" || { printf 'absent\n'; return 0; }
    if [[ "$id" == "$2" ]]; then printf 'same\n'; else printf 'other\n'; fi
}

# Every tag docker load would apply: the save's manifest, its OCI index and its
# legacy repositories file.
image_tags() {
    local file="$1"
    {
        tar -xzOf "$file" manifest.json | jq -r '.[].RepoTags[]?'
        tar -xzOf "$file" index.json \
            | jq -r '.manifests[].annotations["io.containerd.image.name"] // empty | sub("^docker.io/library/"; "")'
        tar -xzOf "$file" repositories 2>/dev/null \
            | jq -r 'to_entries[] | .key as $repo | .value | keys[] | "\($repo):\(.)"' || true
    } | sort -u
}

server_load_image() {
    local tag="$1" file="$ROOT/images/$2" sha="$3" digest="$4" refs
    [[ "$tag" =~ ^ssp-(app|worker):[0-9A-Za-z][0-9A-Za-z._-]*$ ]] || die "$tag is not an ssp-app or ssp-worker tag"
    [[ "$(sha256sum "$file" | cut -d' ' -f1)" == "$sha" ]] || die "$file arrived damaged"
    [[ "$(image_tags "$file")" == "$tag" ]] || die "$file carries a tag other than $tag: refusing"
    refs="$(tar -xzOf "$file" index.json \
        | jq -r '.manifests[].annotations["org.opencontainers.image.ref.name"] // empty' | sort -u)"
    [[ -z "$refs" || "$refs" == "$tag" || "$refs" == "${tag#*:}" ]] \
        || die "$file names another reference ($refs): refusing"
    [[ "$(server_image_state "$tag" "$digest")" == absent ]] || die "$tag appeared meanwhile: refusing"
    docker load -i "$file"
    [[ "$(server_image_state "$tag" "$digest")" == same ]] || die "$tag did not load as $digest"
}

server_main() {
    local command="${1:-}"
    [[ $# -gt 0 ]] && shift
    # shellcheck source=../_shared/_ssp_data_home.sh
    source "$HERE/_ssp_data_home.sh"
    declare -gA P=()
    live_paths
    case "$command" in
        up) server_up "$@" ;;
        seed-move) server_seed_move "$@" ;;
        down) server_down "$@" ;;
        status) server_status ;;
        logs) compose logs --no-color --tail 200 "$@" ;;
        admin-password) server_admin_password ;;
        old-copies) server_old_copies "$@" ;;
        drive) server_drive "$@" ;;
        image-state) server_image_state "$@" ;;
        load-image) server_load_image "$@" ;;
        *) die "unknown command on the server: $command" ;;
    esac
}

if [[ "${1:-}" == --on-server ]]; then
    shift
    server_main "$@"
else
    local_main "$@"
fi

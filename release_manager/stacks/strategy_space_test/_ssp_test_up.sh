#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_test_up.sh — the test stack's server side for up (DEP-10).
#
# Runs ON THE VPS. Sourced by ssp_test.sh --on-server after its constants and
# helpers (die, say), beside _ssp_data_home.sh and _ssp_test_ops.sh: the paths,
# the env file, the gate, the candle files' modes, the first start and up.
# ─────────────────────────────────────────────────────────────────────────────

live_paths() {
    local contract="$ROOT/live-paths.json"
    SSP_ARCHIVE_ROOT="$(jq -er .data.archive_root "$contract")"
    SSP_SPAN_ROOT="$(jq -er .data.span_root "$contract")"
    SSP_RATES_ROOT="$(jq -er .data.rates_root "$contract")"
    SSP_CANDLES_ROOT="$CANDLES_ROOT"
    SSP_RECORDER_ROOT="$(jq -er .data.recorder_root "$contract")"
    SSP_UID="$(jq -er .data.uid "$contract")"
    DUMP_DIR="$(jq -er .database.dump_dir "$contract")"
    SSP_VERSION="$(cat "$ROOT/version" 2>/dev/null || printf 'none')"
    SSP_MARKET_ROOT="$DATA_HOME/market"
    SSP_REGISTRY_ROOT="$DATA_HOME/registry"
    SSP_LOTS_ROOT="$DATA_HOME/lots"
    export SSP_ARCHIVE_ROOT SSP_SPAN_ROOT SSP_CANDLES_ROOT SSP_UID SSP_VERSION \
        SSP_MARKET_ROOT SSP_REGISTRY_ROOT SSP_LOTS_ROOT SSP_RATES_ROOT SSP_RECORDER_ROOT
    # P is the associative array server_main declares, read by _ssp_data_home.sh.
    # shellcheck disable=SC2034,SC2154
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
        --arg span "$SSP_SPAN_ROOT" --arg rates "$SSP_RATES_ROOT" --arg candles "$SSP_CANDLES_ROOT" --arg hba "$ROOT/pg_hba.conf" \
        --arg market "$SSP_MARKET_ROOT" --arg registry "$SSP_REGISTRY_ROOT" --arg lots "$SSP_LOTS_ROOT" \
        --arg recorder "$SSP_RECORDER_ROOT" --arg profile "$ROOT/profile" --argjson nproc "${SSP_GATE_NPROC:-$(nproc)}" \
        --argjson memtotal "${SSP_GATE_MEM_BYTES:-$(awk '/^MemTotal:/ { print $2 * 1024 }' /proc/meminfo)}" \
        -f "$ROOT/gate.jq" 2>/dev/null)" \
        || die "the gate could not read $COMPOSE_NAME"
    [[ -z "$problems" ]] || die "refusing $COMPOSE_NAME: $problems"
    awk '!/^[[:space:]]*(#|$)/ && $1 != "local" && $NF != "scram-sha-256" { bad = 1 } END { exit bad }' \
        "$ROOT/pg_hba.conf" || die "refusing pg_hba.conf: a network line without scram-sha-256"
}

# The repo-rate tool's folder is the live one, beonedge's, read as it is: up
# refuses a missing one by name, before anything is moved or started, where
# docker would refuse it later with less to say.
check_rates_folder() {
    [[ -d "$1" ]] || die "no rates folder $1: as the user that runs tools/repo-rate, run mkdir -p $1"
    say "rates folder present"
}

# tickvault's running day (PRJ-31): three of its folders, never made here.
check_recorder_folders() {
    local folder
    for folder in INDICES INDICES_FnO _instruments; do
        [[ -d "$1/$folder" ]] || die "no recorder folder $1/$folder: tickvault makes it, nothing here does"
    done
    say "recorder folders present"
}

# The candle files are beonedge's, written under its umask 0002 (folders 775,
# files 664), and the app reads them as uid 10001, so as other: the root, 1MIN
# and every folder under it need o+rx, and every .bin.zst o+r. The first that
# lacks it stops up, named with its mode, before anything is moved or started.
# Nothing else is asked of the files: a .partial or another name is never read,
# and the downloader's folders beside 1MIN are never walked. A cold walk of
# beonedge's 1MIN took 78 s on 2026-12-07, a warm one 1 s.
check_candle_modes() {
    local root="$1" found
    [[ -d "$root" ]] || die "no candle folder $root"
    [[ -d "$root/1MIN" ]] || die "no 1MIN folder in $root"
    found="$(find "$root" -maxdepth 0 ! -perm -005 -printf '%p is mode %m' -quit)"
    if [[ -z "$found" ]]; then
        found="$(find "$root/1MIN" \( -type d ! -perm -005 -printf '%p is mode %m' -quit \) \
            -o \( -type f -name '*.bin.zst' ! -perm -004 -printf '%p is mode %m' -quit \))" \
            || die "could not walk the candle files under $root/1MIN"
    fi
    [[ -z "$found" ]] || die "refusing the candle files: $found, and the app reads them as other," \
        "so every folder needs o+rx and every .bin.zst o+r"
    say "candle files: $root/1MIN readable by the app as other"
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
# claims within a second of starting, so the admin rows, the hold's setting
# among them (off, DEP-17), must be in place before it first runs.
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
    local dump table toc rows="$ROOT/env/admin_tables.sql"
    local only=() held=()
    # shellcheck disable=SC2064
    trap "rm -f -- '$rows'" EXIT
    trap 'exit 130' INT TERM HUP
    [[ -d "$DUMP_DIR" ]] || die "no dump folder $DUMP_DIR"
    dump="$(find "$DUMP_DIR" -maxdepth 1 -type f -name '*-before-*.dump' -printf '%f\n' | sort | tail -n 1)"
    [[ -n "$dump" ]] || die "no pre-deploy dump (*-before-*.dump) in $DUMP_DIR"
    say "admin tables from $dump"
    for table in "${ADMIN_TABLES[@]}"; do only+=(-t "$table"); done
    toc="$(docker exec -i ssp-test-postgres pg_restore -l < "$DUMP_DIR/$dump")" \
        || die "pg_restore could not list $dump"
    for table in "${HELD_TABLES[@]}"; do
        if grep -q " TABLE DATA public $table " <<<"$toc"; then only+=(-t "$table"); held+=("$table"); fi
    done
    say "copied when the dump holds them: ${HELD_TABLES[*]}; this one holds: ${held[*]:-none}"
    (
        umask 077
        docker exec -i ssp-test-postgres pg_restore --data-only --no-owner --no-privileges \
            -f - "${only[@]}" < "$DUMP_DIR/$dump" \
            | sed -e 's/^COPY public\./COPY ssp_import./' > "$rows"
        for table in "${held[@]}"; do
            printf "insert into ssp_import.held (name) values ('%s');\n" "$table" >> "$rows"
        done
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
    check_candle_modes "$SSP_CANDLES_ROOT"
    check_rates_folder "$SSP_RATES_ROOT"
    check_recorder_folders "$SSP_RECORDER_ROOT"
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

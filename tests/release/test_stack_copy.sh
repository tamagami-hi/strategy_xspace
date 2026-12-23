#!/usr/bin/env bash
# The test stack's copy of the live admin tables (DEP-10, Q206): up copies them
# from the newest pre-deploy dump through the stack's own copy_admin_tables, and
# market_event_spans with them when the dump holds it. A dump from a release
# before migration 0015 holds no spans, so the test's own stay; its events come
# across as every underlying's, since it has no underlying column (0017).
set -u
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TEST_STACK="$ROOT/release_manager/stacks/strategy_space_test"
PG_IMAGE="$(sed -n 's/^def postgres_image: "\(.*\)";$/\1/p' "$TEST_STACK/gate.jq")"
PG=ssp-test-copy-check-$$
WORK="$(mktemp -d)"
trap 'command docker rm -f "$PG" >/dev/null 2>&1; rm -rf "$WORK"' EXIT
FAILED=0
LIVE_ADMIN=00000000-0000-0000-0000-00000000000a
TEST_ADMIN=00000000-0000-0000-0000-00000000000b

check() {
    if [[ "$2" == "$3" ]]; then
        printf 'ok    %s\n' "$1"
    else
        printf 'FAIL  %s\n      expected: %s\n      found:    %s\n' "$1" "$3" "$2"
        FAILED=1
    fi
}

docker() {
    local args=() arg
    for arg in "$@"; do
        if [[ "$arg" == ssp-test-postgres ]]; then args+=(-e POSTGRES_DB=test_db "$PG"); else args+=("$arg"); fi
    done
    command docker "${args[@]}"
}

die() { printf 'copy: %s\n' "$*" >&2; exit 1; }
say() { printf '   %s\n' "$*"; }

sql() { command docker exec -i "$PG" psql -X -q -t -A -v ON_ERROR_STOP=1 -U postgres "$@"; }

migrated() {
    local database="$1" last="$2" file
    sql -c "create database $database" >/dev/null
    for file in "$ROOT"/migrations/*.sql; do
        [[ "$(basename "$file")" > "$last" ]] && break
        sql -d "$database" <"$file" >/dev/null || die "$file did not apply to $database"
    done
}

migrated_after() {
    local database="$1" after="$2" file
    for file in "$ROOT"/migrations/*.sql; do
        [[ "$(basename "$file")" > "$after" ]] || continue
        sql -d "$database" <"$file" >/dev/null || die "$file did not apply to $database"
    done
}

user() {
    sql -d "$1" -c "insert into users (id, username, email, role, password_hash, must_change_password, active)
        values ('$2', '$3', '$3@example.invalid', 'admin', 'x', false, true)" >/dev/null
}

dumped() {
    command docker exec "$PG" pg_dump -U postgres -Fc "$1" >"$WORK/dumps/$2"
}

copied() {
    (
        ROOT="$WORK/stack"
        DUMP_DIR="$WORK/dumps"
        eval "$(sed -n '/^ADMIN_TABLES=(/,/)$/p; /^HELD_TABLES=(/p' "$TEST_STACK/ssp_test.sh")"
        # shellcheck source=release_manager/stacks/strategy_space_test/_ssp_test_up.sh
        source "$TEST_STACK/_ssp_test_up.sh"
        copy_admin_tables
    ) >/dev/null
}

mkdir -p "$WORK/dumps" "$WORK/stack/env"
cp "$TEST_STACK/admin_tables_before.sql" "$TEST_STACK/admin_tables_after.sql" "$WORK/stack/"

command docker run -d -q --rm --name "$PG" -e POSTGRES_PASSWORD=check -e POSTGRES_USER=postgres \
    -e POSTGRES_DB=postgres "$PG_IMAGE" >/dev/null
for _ in $(seq 60); do command docker exec "$PG" pg_isready -q -h 127.0.0.1 -U postgres 2>/dev/null && break; sleep 1; done
sleep 2

migrated old_live 0014_rate_import.sql
user old_live "$LIVE_ADMIN" live
sql -d old_live -c "insert into market_events (date, kind, description, source, entered_by, entered_at)
    values ('2026-02-01', 'budget', 'Union budget', 'entered by admin', '$LIVE_ADMIN', now())" >/dev/null
dumped old_live ssp-20261201-before-1.dump

migrated test_db 9999
user test_db "$TEST_ADMIN" test
sql -d test_db -c "insert into market_event_spans (first_day, last_day, source, entered_by, entered_at)
    values ('2026-01-01', '2026-03-31', 'the test''s own', '$TEST_ADMIN', now())" >/dev/null

psql_target() { sql -d test_db "$@"; }

copied
check "an old dump copies its events, each for every underlying" \
    "$(psql_target -c "select description, coalesce(underlying, 'every'), entered_by from market_events")" \
    "Union budget|every|$TEST_ADMIN"
check "and leaves the test's own spans, since it holds none" \
    "$(psql_target -c "select source from market_event_spans")" "the test's own"

migrated new_live 9999
user new_live "$LIVE_ADMIN" live
sql -d new_live -c "insert into market_events (date, kind, description, source, entered_by, entered_at, underlying)
    values ('2026-02-01', 'budget', 'Union budget', 'entered by admin', '$LIVE_ADMIN', now(), 'NIFTY')" >/dev/null
sql -d new_live -c "insert into market_event_spans (first_day, last_day, source, entered_by, entered_at)
    values ('2025-01-01', '2026-11-30', 'the live spans', '$LIVE_ADMIN', now()),
           ('2026-12-01', '2026-12-31', 'December', '$LIVE_ADMIN', now())" >/dev/null
sql -d new_live -c "insert into full_weekend_sessions (date, exchange, description, source, entered_by, entered_at)
    values ('2025-02-01', 'NSE', 'Union budget, a full session', 'NSE circular', '$LIVE_ADMIN', now())" >/dev/null
dumped new_live ssp-20261212-before-2.dump

copied
check "a dump that holds the spans replaces the test's with the live ones" \
    "$(psql_target -c "select string_agg(source || '|' || (entered_by = '$TEST_ADMIN'), ',' order by first_day) from market_event_spans")" \
    "the live spans|true,December|true"
check "a full weekend session comes across, entered by the test admin" \
    "$(psql_target -c "select date || '|' || exchange || '|' || (entered_by = '$TEST_ADMIN') from full_weekend_sessions")" \
    "2025-02-01|NSE|true"
check "and an event keeps its underlying" \
    "$(psql_target -c "select coalesce(underlying, 'every') from market_events")" "NIFTY"
psql_target -c "insert into market_event_spans (first_day, last_day, source, entered_by, entered_at)
    values ('2027-01-01', '2027-01-31', 'next', '$TEST_ADMIN', now())" >/dev/null
check "a span entered after the copy takes the next id" \
    "$(psql_target -c "select count(distinct id) from market_event_spans")" "3"

migrated tied_live 0019_freeze_quantities.sql
user tied_live "$LIVE_ADMIN" live
sql -d tied_live -c "insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb,
        applies_to, effective_from, source, note)
    select exchange, instrument_kind, component, 'both', basis, rate_ppb, applies_to, effective_from, 'a tie', note
    from charge_rates where side <> 'both' order by id limit 1" >/dev/null
migrated_after tied_live 0019_freeze_quantities.sql
dumped tied_live ssp-20261215-before-3.dump

copied
check "a dump whose charge rows tie copies every row, the tie among them" \
    "$(psql_target -c "select count(*) || '|' || count(*) filter (where source = 'a tie') from charge_rates")" \
    "$(sql -d tied_live -c "select count(*) from charge_rates")|1"
check "and a tie entered after the copy is still refused" \
    "$(psql_target -c "insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb,
            applies_to, effective_from, source, note)
        select exchange, instrument_kind, component, 'both', basis, rate_ppb, applies_to, effective_from, 'later', note
        from charge_rates where side <> 'both' and source <> 'a tie' order by id offset 1 limit 1" 2>&1 \
        | grep -o 'a charge row already applies to the same fills from this date')" \
    "a charge row already applies to the same fills from this date"

exit "$FAILED"

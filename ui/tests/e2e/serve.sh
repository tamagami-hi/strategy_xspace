#!/bin/sh
set -u
name="ssp_test_$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
data="$SSP_HOME/target/e2e-data/$name"
psql "$SSP_TEST_DATABASE_URL" -qc "create database $name" || exit 1
master=
first=
second=
worker=
named="$SSP_HOME/target/e2e-data/${SSP_HTTP_ADDR##*:}.database"
rates="$SSP_HOME/target/e2e-data/${SSP_HTTP_ADDR##*:}.rates"
cleanup() {
  [ -n "$master" ] && kill -TERM "$master" 2>/dev/null
  psql "$SSP_TEST_DATABASE_URL" -qc "drop database if exists $name with (force)"
  rm -rf "$data" "$data-span" "$named" "$rates"
}
trap cleanup EXIT
trap 'for each in "$first" "$second" "$worker"; do [ -n "$each" ] && kill -TERM "$each" 2>/dev/null; done' TERM INT
mkdir -p "$data"
printf '%s\n' "$name" > "$named"
export SSP_DATABASE_URL="${SSP_TEST_DATABASE_URL%/*}/$name"
export SSP_APP_DATA_DIR="$data"
export SSP_SPAN_DIR="$data-span"
rm -rf "$rates"
mkdir -p "$rates"
printf '[]\n' > "$rates/changes.json"
export SSP_RATES_DIR="$rates"
candles="$SSP_HOME/tests/fixtures/candles/OHLC"
[ -d "$candles/1MIN" ] && export SSP_CANDLES_DIR="$candles"
node "$SSP_HOME/ui/tests/e2e/spanDays.mjs" "$SSP_SPAN_DIR" || exit 1
node "$SSP_HOME/ui/tests/e2e/lotMaster.mjs" &
master=$!
"$SSP_HOME/target/debug/ssp-app" &
first=$!
until curl -sf "http://$SSP_HTTP_ADDR/health" >/dev/null; do
  kill -0 "$first" 2>/dev/null || exit 1
  sleep 0.2
done
today=$(TZ=Asia/Kolkata date +%F)
for exchange in NSE BSE; do
  psql "$SSP_DATABASE_URL" -qc "insert into exchange_holidays (date, exchange, description, source, entered_by, entered_at)
    select '$today', '$exchange', 'the end-to-end run', 'e2e', id, now() from users where username = '$SSP_ADMIN_USERNAME'"
done
psql "$SSP_DATABASE_URL" -v ON_ERROR_STOP=1 -qc "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at, note)
  select '$today', 55000000, id, now(), 'a test value of the end-to-end run, not an RBI repo rate' from users where username = '$SSP_ADMIN_USERNAME'" || exit 1
scanned="select count(*) from jobs where kind = 'market_scan' and status = 'done'"
until [ "$(psql "$SSP_DATABASE_URL" -Atc "$scanned")" != "0" ]; do
  kill -0 "$first" 2>/dev/null || exit 1
  sleep 0.2
done
SSP_HTTP_ADDR="$SSP_SECOND_HTTP_ADDR" SSP_DEV_ACCESS_EMAIL="$SSP_SECOND_ACCESS_EMAIL" "$SSP_HOME/target/debug/ssp-app" &
second=$!
(cd "$SSP_HOME/python" && exec .venv/bin/python -m ssp_worker) &
worker=$!
wait "$first"
wait "$first"
kill -TERM "$second" "$worker" 2>/dev/null
wait "$second"
wait "$worker"

#!/bin/sh
set -u
tree=$(git -C "$(dirname "$0")" rev-parse --show-toplevel)
here="$tree/docs/engine/reports/2026-11-30"
: "${SSP_TEST_DATABASE_URL:?set it to the local Postgres, as the README's Getting started says}"
: "${SSP_ARCHIVE_DIR:?set it to an archive that holds NIFTY on the day measured}"
export SSP_HTTP_ADDR=127.0.0.1:31550 SSP_SECOND_HTTP_ADDR=127.0.0.1:31551
export SSP_SECOND_ACCESS_EMAIL=e2e@strategyspace.test SSP_HOME="$tree/"
export SSP_LOT_MASTER_URL=http://127.0.0.1:31552/api-scrip-master-detailed.csv
export SSP_REQUIRE_ACCESS=false SSP_DEV_ACCESS_EMAIL=e2e@strategyspace.test
export SSP_ADMIN_USERNAME=e2e-admin SSP_ADMIN_PASSWORD='the end-to-end admin password' SSP_LOG=warn
scratch="$tree/.temp/levels-measure"
mkdir -p "$scratch"
cd "$tree/ui" || exit 1
sh tests/e2e/serve.sh > "$scratch/serve.log" 2>&1 &
server=$!
until curl -sf "http://$SSP_SECOND_HTTP_ADDR/health" >/dev/null; do
  kill -0 "$server" 2>/dev/null || { echo "the app did not start: $scratch/serve.log"; exit 1; }
  sleep 1
done
BASE="http://$SSP_HTTP_ADDR" DAY="${DAY:-2026-11-05}" SPEC="$(cat "$here/${SPEC_FILE:-d43-levels-trailed.json}")" node "$here/d43-levels-measure.mjs"
code=$?
for p in $(pgrep -f "target/debug/ssp-app"); do echo "pid $p $(grep -E 'VmHWM|VmRSS' /proc/$p/status | tr -s ' ' | tr '\n' ' ')"; done
kill -TERM "$server"
wait "$server"
exit $code

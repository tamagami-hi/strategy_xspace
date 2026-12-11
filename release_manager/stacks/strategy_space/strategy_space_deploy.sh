#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# ─────────────────────────────────────────────────────────────────────────────
# strategy_space_deploy.sh — VPS-native deploy entry point.
#
# Runs ON THE VPS, in the stack directory. Invoked either by the operator
# machine (release_manager/status.sh --do deploy) or by hand:
#
#     ssh beonedge 'cd /srv/dev_stack/STRATEGY_SPACE/strategy_space && ./strategy_space_deploy.sh'
#
# All logic is shared. This file declares identity and policy only.
#
# Policy: confirmation required. A deploy stops every replay, backtest and live
# stream in flight, so it is never silent.
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# shellcheck source=../_shared/_ssp_lib.sh
source "$HERE/_ssp_lib.sh"
# shellcheck source=../_shared/_ssp_data_home.sh
source "$HERE/_ssp_data_home.sh"
# shellcheck source=../_shared/_ssp_candles.sh
source "$HERE/_ssp_candles.sh"
# shellcheck source=../_shared/_ssp_deploy.sh
source "$HERE/_ssp_deploy.sh"

SSP_REQUIRE_CONFIRM=true

ssp_deploy_main "$HERE/paths.json" "$@"

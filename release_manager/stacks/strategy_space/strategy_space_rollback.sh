#!/usr/bin/env bash
# shellcheck source-path=SCRIPTDIR
# ─────────────────────────────────────────────────────────────────────────────
# strategy_space_rollback.sh — VPS-native rollback entry point.
#
# Runs ON THE VPS, in the stack directory:
#
#     ssh beonedge 'cd /srv/dev_stack/STRATEGY_SPACE/strategy_space && ./strategy_space_rollback.sh --list'
#
# All logic is shared. This file declares identity only.
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# shellcheck source=../_shared/_ssp_lib.sh
source "$HERE/_ssp_lib.sh"
# shellcheck source=../_shared/_ssp_data_home.sh
source "$HERE/_ssp_data_home.sh"
# shellcheck source=../_shared/_ssp_rollback.sh
source "$HERE/_ssp_rollback.sh"

ssp_rollback_main "$HERE/paths.json" "$@"

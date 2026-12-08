#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_rollback.sh — the generic VPS-native rollback flow.
#
# Runs ON THE VPS. Restores a previously archived release: its images and the
# compose file that started them, as a matched pair.
#
# Volumes, the replay cache and the database are never touched here. The previous
# image runs against what the current one left, which is safe only because stored
# formats (the replay cache, the schema) stay backward compatible for one release:
# ssp-app and ssp-worker start on a schema a later release migrated. Restoring a
# dump is a separate, manual decision (APP_GUIDE.md). A release from before the
# market data folders (DEP-12) mounts the app data alone and reads the old copies
# the move left there (_ssp_data_home.sh).
# ─────────────────────────────────────────────────────────────────────────────

ssp_rollback_main() {
    local paths_file="$1"; shift

    local TARGET='' ASSUME_YES=false SKIP_CHECKS=false LIST_ONLY=false
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --to)          TARGET="${2:-}"; shift 2 ;;
            --list)        LIST_ONLY=true; shift ;;
            --yes|-y)      ASSUME_YES=true; shift ;;
            --skip-checks) SKIP_CHECKS=true; shift ;;
            --help|-h)     ssp_rollback_usage; return 0 ;;
            *) printf 'Unknown argument: %s\n' "$1" >&2; ssp_rollback_usage >&2; return 1 ;;
        esac
    done

    require_cmds jq sha256sum gzip find sort
    ssp_load_paths "$paths_file"
    P[paths_file]="$paths_file"

    title "strategy space rollback · ${P[stack]}"

    local current available
    current="$(ssp_current_version)"
    # Newest archive last, by when it was archived.
    available="$(find "${P[rollback_images]}" -mindepth 1 -maxdepth 1 -type d -printf '%T@\t%f\n' 2>/dev/null \
                 | sort -n | cut -f2 || true)"

    if [[ "$LIST_ONLY" == true ]]; then
        printf '\n   current: %s\n\n   available rollback targets (oldest first):\n' "${current:-<none>}"
        if [[ -n "$available" ]]; then
            printf '%s\n' "$available" | sed 's/^/     /'
        else
            printf '     <none>\n'
        fi
        if [[ "${P[db_enabled]}" == true ]]; then
            printf '\n   database dumps (newest last):\n'
            find "${P[db_dump_dir]}" -maxdepth 1 -type f -name '*.dump' -printf '     %f\n' 2>/dev/null \
                | sort | tail -n 5
        fi
        printf '\n'
        return 0
    fi

    [[ -n "$available" ]] || die "no rollback archives under ${P[rollback_images]}"

    if [[ -z "$TARGET" ]]; then
        TARGET="$(printf '%s\n' "$available" | grep -vx -- "${current:-}" | tail -n1 || true)"
        [[ -n "$TARGET" ]] || die "no rollback target other than the running version"
        info "no --to given; selecting $TARGET"
    fi

    [[ "$TARGET" != "$current" ]] || die "$TARGET is already the running version"
    [[ "$TARGET" =~ ^[A-Za-z0-9._-]+$ ]] || die "refusing an unsafe version label: $TARGET"

    local rb="${P[rollback_images]}/$TARGET"
    [[ -d "$rb" ]] || die "no rollback archive for $TARGET at $rb"

    ssp_lock
    ssp_open_log deploy
    ssp_assert_docker
    ssp_assert_env
    ssp_assert_data_mounts

    step "1/6 verify the rollback archive"
    ssp_rollback_verify "$rb"
    ssp_warn_span_folder "$rb/${P[compose_name]}"
    ssp_warn_rates_folder "$rb/${P[compose_name]}"
    ssp_assert_data_home_for "$rb/${P[compose_name]}"

    step "2/6 confirm"
    if [[ "$ASSUME_YES" != true ]]; then
        ssp_confirm "Roll ${current:-<none>} back to $TARGET? The database and the replay cache stay as they are." \
            "rollback needs --yes when running non-interactively" \
            || { warn "aborted by operator"; return 0; }
    fi

    step "3/6 load the archived images"
    local archive path
    while IFS=$'\t' read -r _ archive; do
        path="$rb/$archive"
        [[ -f "$path" ]] || die "rollback archive is missing $archive"
        gzip -dc "$path" | "$(docker_bin)" image load >/dev/null \
            || die "failed to load $archive from the rollback archive"
        info "restored $archive"
    done < <(ssp_images)

    step "4/6 restore the matching compose file"
    if [[ -f "$rb/${P[compose_name]}" ]]; then
        cp "$rb/${P[compose_name]}" "${P[compose_file]}"
        ok "compose file restored from the archive"
    else
        warn "archive has no compose file — keeping the current one"
    fi

    step "5/6 start the restored release"
    ssp_use_version "$TARGET"
    ssp_validate_compose
    compose up -d --remove-orphans || die "failed to start the restored release"
    compose ps

    step "6/6 health gate"
    if [[ "$SKIP_CHECKS" == true ]]; then
        warn "health gate SKIPPED by flag"
    elif ! ssp_health_gate; then
        ssp_capture_app_log "rollback-failed-$TARGET"
        ssp_write_version "$TARGET" "$current" unhealthy
        die "rolled back to $TARGET but it did not come up healthy — manual intervention required"
    fi

    ssp_write_version "$TARGET" "$current" rolled-back
    ssp_update_registry "$TARGET"
    ssp_check_edge

    ssp_summary "Rollback complete" \
        "stack=${P[stack]}" \
        "restored=$TARGET" \
        "was=${current:-<none>}" \
        "log=${SSP_LOG_FILE:-<none>}"
}

ssp_rollback_usage() {
    cat <<'USAGE'
Restore a previously archived release.

  --to VERSION    which release to restore (default: newest archived, not current)
  --list          show the current version, rollback targets and recent dumps
  --yes, -y       skip the confirmation prompt
  --skip-checks   start the release but do not gate on health
  --help, -h      this message

Images and the compose file are restored. The database and the replay cache are
not: each dump in the backup tree is a separate, manual way back (APP_GUIDE.md).
USAGE
}

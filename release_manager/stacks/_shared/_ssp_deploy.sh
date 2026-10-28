#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_deploy.sh — the generic VPS-native deployment flow.
#
# Runs ON THE VPS. Sourced by <stack>_deploy.sh, which supplies only identity and
# policy. Everything else is driven by paths.json.
#
# Contract with the operator machine: by the time this runs, deploy.sh has placed
# manifest.json, paths.json, checksums.sha256, the compose file and
# images/*.tar.gz into the stack directory. This script owns every
# docker command from here on; deploy.sh runs none.
# ─────────────────────────────────────────────────────────────────────────────

ssp_deploy_main() {
    local paths_file="$1"; shift

    local ASSUME_YES=false SKIP_CHECKS=false FORCE=false RELOAD=false
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --yes|-y)      ASSUME_YES=true; shift ;;
            --skip-checks) SKIP_CHECKS=true; shift ;;
            --force)       FORCE=true; shift ;;
            --reload)      RELOAD=true; shift ;;
            --help|-h)     ssp_deploy_usage; return 0 ;;
            *) printf 'Unknown argument: %s\n' "$1" >&2; ssp_deploy_usage >&2; return 1 ;;
        esac
    done

    require_cmds jq sha256sum gzip find sort
    ssp_load_paths "$paths_file"
    P[paths_file]="$paths_file"

    if [[ "$RELOAD" == true ]]; then
        ssp_reload_main "$ASSUME_YES"
        return
    fi

    printf '\n%s═══ strategy space deploy · %s (%s) ═══%s\n' \
        "$_c_bold" "${P[stack]}" "${P[environment]}" "$_c_rst"

    step "1/13 acquire deployment lock"
    ssp_lock

    step "2/13 verify release directory"
    [[ -d "${P[stack_dir]}" ]]     || die "stack directory missing: ${P[stack_dir]}"
    [[ -f "${P[compose_file]}" ]]  || die "compose file missing: ${P[compose_file]}"
    [[ -f "${P[manifest_file]}" ]] || die "manifest.json missing — ship a bundle first"
    ok "release directory present"

    step "3/13 verify backup and log tree"
    ssp_assert_backup_tree
    ssp_open_log deploy

    step "4/13 check disk space"
    local need; need="$(ssp_required_space_mib)"
    ssp_assert_space "${P[stack_dir]}" "$need"
    ssp_assert_space "${P[backup_root]}" "$need"

    step "5/13 reconcile versions"
    local current incoming
    current="$(ssp_current_version)"
    incoming="$(ssp_incoming_version)"
    info "currently deployed: ${current:-<none>}"
    info "incoming release:   $incoming"
    if [[ -n "$current" && "$current" == "$incoming" ]]; then
        if [[ "$FORCE" == true ]]; then
            warn "$incoming is already deployed — proceeding because --force was given"
        else
            die "$incoming is already deployed (use --force to redeploy)"
        fi
    fi

    step "6/13 verify checksums"
    ssp_verify_checksums

    step "7/13 verify docker and environment"
    ssp_assert_docker
    ssp_assert_env
    ssp_assert_data_mounts
    SSP_VERSION_FOR_COMPOSE="$incoming"
    ssp_validate_compose

    if [[ "${SSP_REQUIRE_CONFIRM:-false}" == true && "$ASSUME_YES" != true ]]; then
        if [[ -t 0 ]]; then
            local reply
            printf '\n%s  ➜ Deploy %s to %s? [y/N] %s' \
                "$_c_bold" "$incoming" "${P[environment]}" "$_c_rst"
            read -r reply || reply=''
            [[ "$reply" == [yY] || "$reply" == [yY][eE][sS] ]] \
                || { warn "aborted by operator"; return 0; }
        else
            die "this stack needs --yes when running non-interactively"
        fi
    fi

    # Before anything changes. Only when a database is declared: the new image
    # would migrate its schema at start, so this is the last moment the database
    # matches the outgoing release.
    step "8/13 dump the database (if one is declared)"
    ssp_dump_database "before-$incoming"

    step "9/13 archive the outgoing release"
    if [[ -n "$current" ]]; then
        ssp_archive_current_images "${P[rollback_images]}/$current" "$current"
    else
        info "first deploy — nothing to preserve"
    fi

    step "10/13 load new images"
    ssp_load_images
    ssp_assert_images_present "$incoming"

    step "11/13 start the stack"
    # --remove-orphans is scoped to this compose project, so it removes only a
    # service this stack renamed between releases, never another stack's
    # container on this shared box.
    compose up -d --remove-orphans || ssp_deploy_fail "$current" "$incoming" "compose up failed"
    compose ps

    step "12/13 health gate"
    local healthy=true
    if [[ "$SKIP_CHECKS" == true ]]; then
        warn "health gate SKIPPED by flag — this version is recorded unverified"
    else
        ssp_health_gate || healthy=false
    fi
    if [[ "$healthy" != true ]]; then
        ssp_capture_app_log "failed-$incoming"
        ssp_deploy_fail "$current" "$incoming" "health gate failed"
    fi

    ssp_write_version "$incoming" "$current" active
    ssp_update_registry "$incoming"

    step "13/13 retention"
    # Last, deliberately: a failure above must never destroy a rollback target.
    ssp_prune_rollbacks "${P[rollback_images]}" "${P[keep_releases]}"
    ssp_prune_dumps
    # shellcheck disable=SC2046
    ssp_prune_old_images "$incoming" $(ssp_rollback_versions)

    ssp_check_edge

    ssp_summary "Deployment complete" \
        "stack=${P[stack]}" \
        "environment=${P[environment]}" \
        "version=$incoming" \
        "previous=${current:-<none>}" \
        "project=${P[compose_project]}" \
        "log=${SSP_LOG_FILE:-<none>}"
}

# ssp_reload_main <assume_yes> — recreate the RUNNING release's containers so
# an edited .env takes effect. No images change, no version is written, and no
# dump is taken, because nothing about the schema changes.
ssp_reload_main() {
    local assume_yes="$1" current
    printf '\n%s═══ strategy space reload · %s ═══%s\n' "$_c_bold" "${P[stack]}" "$_c_rst"
    ssp_lock
    ssp_open_log deploy
    ssp_assert_docker
    ssp_assert_env
    ssp_assert_data_mounts
    current="$(ssp_current_version)"
    [[ -n "$current" ]] || die "nothing is deployed yet; there is nothing to reload"
    SSP_VERSION_FOR_COMPOSE="$current"
    ssp_validate_compose
    if [[ "$assume_yes" != true ]]; then
        [[ -t 0 ]] || die "reload needs --yes when running non-interactively"
        local reply
        printf '\n%s  ➜ Recreate the %s containers with the current .env? [y/N] %s' \
            "$_c_bold" "$current" "$_c_rst"
        read -r reply || reply=''
        [[ "$reply" == [yY] || "$reply" == [yY][eE][sS] ]] || { warn "aborted by operator"; return 0; }
    fi
    step "recreating containers for $current"
    compose up -d --force-recreate --remove-orphans || die "compose up failed"
    compose ps
    step "health gate"
    ssp_health_gate || { ssp_capture_app_log "reload-failed-$current"; die "reloaded, but the app is not healthy — check .env"; }
    ssp_check_edge
    ssp_summary "Reload complete" "version=$current" "log=${SSP_LOG_FILE:-<none>}"
}

ssp_deploy_usage() {
    cat <<'USAGE'
Deploy the staged release in this directory.

  --yes, -y       skip the confirmation prompt
  --skip-checks   start the stack but do not gate on health
  --force         redeploy even if this version is already active
  --reload        recreate the running release's containers with the current .env
  --help, -h      this message

manifest.json, paths.json, checksums.sha256, the compose file and
images/*.tar.gz must already be present; the operator machine's deploy.sh
places them here.
USAGE
}

# ssp_deploy_fail <previous> <attempted> <reason>
#
# Marks the release failed and attempts an IMAGE-LEVEL rollback. Volumes, the
# replay cache and any database are not restored: the previous image must run
# against whatever the failed one left, which is why stored formats and any
# migration stay backward compatible with the release before them. A dump taken
# in step 8 is the manual way back; restoring it automatically would discard
# every result written since.
ssp_deploy_fail() {
    local previous="$1" attempted="$2" reason="$3"
    warn "deployment failed: $reason"
    compose logs --tail 40 2>/dev/null || true

    if [[ -z "$previous" ]]; then
        ssp_write_version "" "" failed "$attempted"
        die "deployment failed and there is no previous version to restore"
    fi

    local rb="${P[rollback_images]}/$previous"
    if [[ ! -d "$rb" ]]; then
        ssp_write_version "$previous" "" failed "$attempted"
        die "deployment failed and no rollback archive exists at $rb"
    fi

    step "AUTO-ROLLBACK to $previous"
    ssp_rollback_verify "$rb"

    local key archive path
    while IFS=$'\t' read -r key archive; do
        path="$rb/$archive"
        if [[ ! -f "$path" ]]; then
            ssp_write_version "$previous" "" failed "$attempted"
            die "rollback archive is missing $archive — auto-rollback aborted"
        fi
        if ! gzip -dc "$path" | "$(docker_bin)" image load >/dev/null 2>&1; then
            ssp_write_version "$previous" "" failed "$attempted"
            die "rollback archive $archive would not load — auto-rollback aborted"
        fi
        info "restored $archive"
    done < <(ssp_images)

    [[ -f "$rb/${P[compose_name]}" ]] && cp "$rb/${P[compose_name]}" "${P[compose_file]}"

    SSP_VERSION_FOR_COMPOSE="$previous"
    if compose up -d --remove-orphans >/dev/null 2>&1 && ssp_health_gate; then
        ssp_write_version "$previous" "$attempted" rolled-back
        ssp_update_registry "$previous"
        [[ "${P[db_enabled]}" != true ]] || warn "the database was NOT restored; the pre-deploy dump is in ${P[db_dump_dir]}"
        die "deployment failed ($reason) — automatically rolled back to $previous"
    fi

    ssp_write_version "$previous" "" failed "$attempted"
    die "deployment failed ($reason) AND automatic rollback did not come up healthy — manual intervention required"
}

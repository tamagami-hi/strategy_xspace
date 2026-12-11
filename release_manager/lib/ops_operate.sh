#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# ops_operate.sh — operating the deployed stack from this computer: rollback,
# reload, logs, containers, the readiness diagnosis and the resource report.
#
# Same division of labour as shipping: anything that changes containers runs in
# the VPS-native script, which holds the lock. The rest is read-only.
# ─────────────────────────────────────────────────────────────────────────────

# op_rollback <paths.json> <stack> [--list | --to VERSION | --latest] [--yes]
op_rollback() {
    local paths_file="$1" stack="$2"; shift 2
    local remote_dir script
    local -a args=()
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --list)   args+=(--list); shift ;;
            --latest) shift ;;
            --to)
                [[ "${2:-}" =~ ^[A-Za-z0-9._-]+$ ]] || { err "--to needs a version label"; exit 1; }
                args+=(--to "$2"); shift 2 ;;
            --yes|-y) args+=(--yes); shift ;;
            *) err "unknown rollback option: $1"; exit 1 ;;
        esac
    done
    remote_dir="$(paths_get "$paths_file" .vps.stack_dir)" || exit 1
    assert_safe_remote_dir "$remote_dir" || exit 1
    script="$(stack_attr "$stack" rollback)"
    banner "ROLLBACK · $stack"
    field "remote" "${SSP_SSH_ALIAS}:${remote_dir}"
    ssp_ssh "test -x '$remote_dir/$script'" \
        || { err "no rollback script on the VPS — has a bundle ever been shipped?"; exit 1; }
    ship_remote_run "$remote_dir" "$script" "${args[@]}"
}

# op_reload <paths.json> <stack> [--yes] — recreate the running release's
# containers with the current on-VPS .env. Nothing is shipped and the version
# does not change; this is how an edited .env takes effect.
op_reload() {
    local paths_file="$1" stack="$2"; shift 2
    local remote_dir
    remote_dir="$(paths_get "$paths_file" .vps.stack_dir)" || exit 1
    assert_safe_remote_dir "$remote_dir" || exit 1
    banner "RELOAD · $stack"
    ship_remote_run "$remote_dir" "$(stack_attr "$stack" deploy)" --reload "$@"
}

op_logs() {
    local paths_file="$1" file="${2:-}" dir
    dir="$(paths_get "$paths_file" .backup.deploy_log)" || exit 1
    assert_safe_remote_dir "$dir" || exit 1
    step "last 8 deploy logs in $dir"
    ssp_ssh "ls -1t '$dir' 2>/dev/null | head -8" || warn "none found"
    if [[ -z "$file" && "$UI_INTERACTIVE" == true ]]; then
        prompt 'log filename to view (blank for the newest): '
        read -r file || file=''
    fi
    if [[ -z "$file" ]]; then
        file="$(ssp_ssh "ls -1t '$dir' 2>/dev/null | head -1" || true)"
        [[ -n "$file" ]] || return 0
    fi
    [[ "$file" =~ ^[A-Za-z0-9._-]+$ ]] || { err "invalid log filename"; exit 1; }
    printf '\n'
    ssp_ssh "tail -n 80 -- '$dir/$file'" || { err "cannot read that log"; exit 1; }
}

op_containers() {
    local paths_file="$1" project
    project="$(paths_get "$paths_file" .vps.compose_project)" || exit 1
    step "containers in project $project"
    ssp_ssh "docker ps -a --filter 'label=com.docker.compose.project=$project' --format 'table {{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}'"
    printf '\n'
    step "last 15 lines from each"
    ssp_ssh "for name in \$(docker ps -a --filter 'label=com.docker.compose.project=$project' --format '{{.Names}}'); do printf '\n── %s\n' \"\$name\"; docker logs --tail 15 \"\$name\" 2>&1; done"
}

# op_diagnose <paths.json> — the readiness check. Counts blockers and names the
# one-line fix for each, so a first deploy is a matter of working down a list.
op_diagnose() {
    local paths_file="$1" blockers=0
    banner "VPS READINESS DIAGNOSIS"
    remote_state_reset
    remote_state_fetch "$paths_file"

    section "connectivity"
    if [[ "$(rs REACHABLE)" == yes ]]; then
        ok "SSH to $SSP_SSH_ALIAS as $(rs USER)"
    else
        err "SSH to $SSP_SSH_ALIAS failed"; return 1
    fi
    [[ "$(rs DOCKER)" == yes ]] && ok "docker usable without sudo" || { err "docker not usable"; blockers=$((blockers+1)); }
    [[ "$(rs COMPOSE)" == yes ]] && ok "docker compose available" || { err "docker compose missing"; blockers=$((blockers+1)); }
    local c
    for c in jq rsync flock curl sha256sum gzip; do
        [[ "$(rs "HAS_$c")" == yes ]] || { err "$c missing on the VPS"; blockers=$((blockers+1)); }
    done

    section "folders"
    local root backup
    root="$(paths_get "$paths_file" .vps.root)"
    backup="$(dirname "$(paths_get "$paths_file" .backup.root)")"
    if [[ "$(rs ROOT_STATE)" == writable && "$(rs BACKUP_STATE)" == writable ]]; then
        ok "$root and $backup writable"
    else
        [[ "$(rs ROOT_STATE)" == writable ]] || err "$root is $(rs ROOT_STATE) ($(rs ROOT_OWNER))"
        [[ "$(rs BACKUP_STATE)" == writable ]] || err "$backup is $(rs BACKUP_STATE) ($(rs BACKUP_OWNER))"
        provision_fix_hint "$(rs USER)" "$root" "$backup"
        blockers=$((blockers+1))
    fi
    [[ "$(rs STACK_PROVISIONED)" == yes ]] && ok "stack directory provisioned" || warn "stack directory not created yet — run Provision"
    field "free (stack)"  "$(rs DISK_STACK)"
    field "free (backup)" "$(rs DISK_BACKUP)"
    field "free (docker)" "$(rs DISK_DOCKER)"
    field "memory"        "$(rs MEM)"

    section "market data"
    if [[ "$(rs ARCHIVE)" == present ]]; then
        ok "archive present: $(rs ARCHIVE_FILES) .bin.zst file(s), newest $(rs ARCHIVE_NEWEST)"
    else
        err "no archive at $(paths_get "$paths_file" .data.archive_root)"; blockers=$((blockers+1))
    fi
    if [[ "$(rs SPAN)" == present ]]; then
        ok "SPAN files present: $(rs SPAN_DAYS) day folder(s), newest $(rs SPAN_NEWEST)"
        case "$(rs SPAN_READABLE)" in
            yes)   ok "the newest day's folder and files are readable by uid $(paths_get "$paths_file" .data.uid)" ;;
            empty) warn "no day is stored yet: every margin reads unknown until one is" ;;
            *)     warn "uid $(paths_get "$paths_file" .data.uid) cannot read the newest day: margins will read unreadable" ;;
        esac
    else
        err "no SPAN folder at $(paths_get "$paths_file" .data.span_root)"; blockers=$((blockers+1))
    fi
    case "$(rs CACHE)" in
        ready) ok "replay cache ready (uid $(rs CACHE_OWNER)), $(rs DISK_CACHE) free on its disk" ;;
        *)     err "replay cache is $(rs CACHE)"
               data_fix_hint "$(paths_get "$paths_file" .data.uid)" "$(paths_get "$paths_file" .data.cache_root)"
               blockers=$((blockers+1)) ;;
    esac
    case "$(rs APP_DATA)" in
        ready) ok "app data ready: $(paths_get "$paths_file" .data.app_data)" ;;
        *)     err "app data is $(rs APP_DATA)"
               data_fix_hint "$(paths_get "$paths_file" .data.uid)" "$(paths_get "$paths_file" .data.app_data)"
               blockers=$((blockers+1)) ;;
    esac
    local candles; candles="$(paths_get_opt "$paths_file" .data.candles_root)"
    case "$(rs CANDLES)" in
        readable)     ok "candle files readable by uid $(paths_get "$paths_file" .data.uid) as other: $candles" ;;
        unconfigured) err "paths.json has no data.candles_root, and the app mounts the candle files"; blockers=$((blockers+1)) ;;
        missing)      err "no candle root at $candles: tools/fyers writes it"; blockers=$((blockers+1)) ;;
        no-1min)      err "no 1MIN folder in the candle root $candles"; blockers=$((blockers+1)) ;;
        *)            err "uid $(paths_get "$paths_file" .data.uid) cannot read a folder of $candles/1MIN: every folder needs o+rx"
                      blockers=$((blockers+1)) ;;
    esac

    section "configuration"
    if [[ "$(rs ENV)" != present ]]; then
        warn ".env not placed yet"; blockers=$((blockers+1))
    elif [[ "$(rs ENV_EMPTY)" == yes ]]; then
        warn ".env is empty"; blockers=$((blockers+1))
    elif [[ "$(rs ENV_MODE)" =~ ^[64]00$ ]]; then
        ok ".env present ($(rs ENV_OWNER) mode $(rs ENV_MODE))"
    else
        warn ".env mode $(rs ENV_MODE) is readable by others — chmod 600 it"
        blockers=$((blockers+1))
    fi

    section "edge"
    case "$(rs EDGE)" in
        active) ok "cloudflared is active" ;;
        '')     info "no edge declared" ;;
        *)      warn "cloudflared is $(rs EDGE) — the site is unreachable from the internet" ;;
    esac
    if [[ "$(rs PLACEHOLDER)" == running ]]; then
        info "port $(rs PORT) is held by the placeholder; the first deploy removes it"
    elif [[ "$(rs PORT_LISTENING)" == yes ]]; then
        [[ "$(rs HEALTH)" == yes ]] && ok "port $(rs PORT) answers /health" || warn "port $(rs PORT) is held but /health does not answer"
        [[ "$(rs FEED_HEALTH)" == yes ]] && ok "the feed answers /health" || warn "the feed does not answer /health"
    else
        info "port $(rs PORT) is free (nothing deployed yet)"
    fi

    section "release"
    if [[ -n "$(rs LIVE_VERSION)" ]]; then
        ok "deployed: $(rs LIVE_VERSION) ($(rs LIVE_STATUS)) at $(rs LIVE_AT)"
    else
        info "not deployed"
    fi
    field "rollbacks" "$(rs ROLLBACKS)"
    [[ -z "$(rs DUMPS)" ]] || field "db dumps" "$(rs DUMPS) (newest: $(rs LAST_DUMP))"

    printf '\n'
    if (( blockers == 0 )); then ok "no blocking issues found"; else err "$blockers blocking issue(s)"; fi
    printf '\n'
    (( blockers == 0 ))
}

# resource_report — what the VPS has left. Never fails a caller.
resource_report() {
    remote_state_reset
    remote_state_fetch "$PATHS_FILE" 2>/dev/null || true
    [[ "$(rs REACHABLE)" == yes ]] || { warn "VPS unreachable — no resource report"; return 0; }
    field "memory"        "$(rs MEM)"
    field "free (stack)"  "$(rs DISK_STACK)"
    field "free (backup)" "$(rs DISK_BACKUP)"
    field "free (docker)" "$(rs DISK_DOCKER)"
    return 0
}

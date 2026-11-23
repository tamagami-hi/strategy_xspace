#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# ops_provision.sh — create the directory tree this pipeline expects on the VPS.
#
# Run from status.sh (Provision menu, or --do provision). Every op_* function
# runs in a subshell, so `exit` ends the operation and returns to the menu.
#
# Idempotent: it creates directories and stages .env.example, and it never
# touches an existing .env.
#
# It never runs sudo. The two roots sit in root-owned parents (/srv/dev_stack
# is the deploy user's, but /srv/backup is root's), so if either root is
# missing or not writable by the deploy user this prints the exact one-line fix
# and stops. Everything under them is then created as the deploy user, the same
# way every sibling stack on this box is laid out.
# ─────────────────────────────────────────────────────────────────────────────

op_provision() {
    local paths_file="$1" stack="$2"
    local root stack_dir backup_project deploy_user dir line
    root="$(paths_get "$paths_file" .vps.root)" || exit 1
    stack_dir="$(paths_get "$paths_file" .vps.stack_dir)" || exit 1
    backup_project="$(dirname "$(paths_get "$paths_file" .backup.root)")"
    for dir in "$root" "$stack_dir" "$backup_project"; do
        assert_safe_remote_dir "$dir" || exit 1
    done

    banner "PROVISION · $stack"
    field "host"   "$(host_describe)"
    field "root"   "$root"
    field "stack"  "$stack_dir"
    field "backup" "$backup_project"

    step "checking SSH connectivity"
    ssp_ssh true 2>/dev/null || { err "cannot reach $SSP_SSH_ALIAS over SSH"; exit 1; }
    ok "SSH ok"

    # Reported, never fixed: changing ownership needs sudo, and sudo on this
    # box asks for a password, which is the operator's alone.
    step "checking both roots are writable by the deploy user"
    local state
    state="$(ssp_ssh "bash -s -- '$root' '$backup_project'" <<'REMOTE' || true
set -u
for dir in "$@"; do
    if [[ ! -e "$dir" ]]; then
        printf 'missing %s\n' "$dir"
    elif [[ -w "$dir" ]]; then
        printf 'ok %s\n' "$dir"
    else
        printf 'readonly %s (%s)\n' "$dir" "$(stat -c '%U:%G %a' "$dir")"
    fi
done
printf 'user %s\n' "$(id -un)"
REMOTE
)"
    deploy_user="$(sed -n 's/^user //p' <<<"$state")"
    if grep -qE '^(missing|readonly) ' <<<"$state"; then
        while IFS= read -r line; do
            [[ "$line" == missing* || "$line" == readonly* ]] && warn "$line"
        done <<<"$state"
        err "the deploy user ${deploy_user:-?} cannot write to the root(s) above"
        provision_fix_hint "${deploy_user:-beonedge}" "$root" "$backup_project"
        exit 1
    fi
    ok "both roots writable by $deploy_user"

    # Every directory comes from the contract, so this cannot drift from what
    # the deploy scripts assert.
    local -a dirs
    mapfile -t dirs < <(jq -r '
        [ .vps.stack_dir, .vps.images_dir,
          .backup.root, .backup.rollback_root, .backup.rollback_images,
          .backup.logs_root, .backup.deploy_log, .backup.app_log,
          (.database.dump_dir // empty) ] | .[]' "$paths_file")
    (( ${#dirs[@]} > 0 )) || { err "the contract declares no directories"; exit 1; }
    # Validated locally before they become part of a remote command line, so a
    # hostile or truncated contract value cannot reach mkdir on the VPS.
    for dir in "${dirs[@]}"; do
        assert_safe_remote_dir "$dir" || exit 1
    done

    step "creating the directory tree"
    # Arguments, not stdin: the heredoc already owns ssh's stdin.
    ssp_ssh "bash -s -- $(printf "'%s' " "${dirs[@]}")" <<'REMOTE' || { err "failed to create the tree"; exit 1; }
set -euo pipefail
for dir in "$@"; do
    [[ -n "$dir" && "$dir" == /* ]] || { printf 'refusing path: %s\n' "$dir" >&2; exit 1; }
    mkdir -p -- "$dir"
    # Dumps (only when a database is declared) and captured logs, which may
    # name strategies and their results, are not for other users on a shared box.
    case "$dir" in
        */db)            chmod 700 -- "$dir" ;;
        */logs|*/logs/*) chmod 750 -- "$dir" ;;
        *)               chmod 755 -- "$dir" ;;
    esac
    printf '  %s\n' "$dir"
done
REMOTE
    ok "directory tree present"

    step "staging .env.example"
    ssp_ssh_opts || exit 1
    local rsync_ssh
    printf -v rsync_ssh '%q ' ssh "${SSP_SSH_OPTS[@]}"
    rsync -az --chmod=F644 -e "$rsync_ssh" \
        "$RM_DIR/stacks/$stack/.env.example" "${SSP_SSH_ALIAS}:${stack_dir}/" \
        || { err "failed to stage .env.example"; exit 1; }
    ok ".env.example staged"

    step "checking docker on the VPS"
    ssp_ssh 'docker info >/dev/null 2>&1' || { err "docker is not usable by the deploy user"; exit 1; }
    ssp_ssh 'docker compose version >/dev/null 2>&1' || { err "docker compose plugin missing"; exit 1; }
    ok "docker and compose usable without sudo"

    provision_check_data "$paths_file"

    local env_state
    env_state="$(ssp_ssh "test -e '$stack_dir/.env' && echo present || echo missing")"
    banner "PROVISIONED"
    if [[ "$env_state" == present ]]; then
        ok ".env is present — left completely untouched"
    else
        warn ".env is not present; a deploy will refuse to run without it"
        printf '\n   Place it yourself at %s:%s/.env with mode 600.\n' "$SSP_SSH_ALIAS" "$stack_dir"
        printf '   .env.example beside it lists every variable. No script here reads,\n'
        printf '   writes or removes that file.\n\n'
    fi
}

# provision_check_data <paths.json> — the archive, the SPAN folder, the cache and
# the app data are reported, never created: the archive is tickvault's, the SPAN
# files are the operator's script's, and the other two must belong to the
# containers' uid, which needs sudo.
provision_check_data() {
    local paths_file="$1" archive span cache app_data uid state
    archive="$(paths_get "$paths_file" .data.archive_root)" || exit 1
    span="$(paths_get "$paths_file" .data.span_root)" || exit 1
    cache="$(paths_get "$paths_file" .data.cache_root)" || exit 1
    app_data="$(paths_get "$paths_file" .data.app_data)" || exit 1
    uid="$(paths_get "$paths_file" .data.uid)" || exit 1
    assert_safe_remote_dir "$archive" || exit 1
    assert_safe_remote_dir "$span" || exit 1
    assert_safe_remote_dir "$cache" || exit 1
    assert_safe_remote_dir "$app_data" || exit 1

    step "checking the market data archive, the SPAN folder, the replay cache and the app data"
    state="$(ssp_ssh "bash -s -- '$archive' '$cache' '$app_data' '$span'" <<'REMOTE' || true
set -u
if [[ -d "$1" ]]; then echo "archive present"; else echo "archive missing"; fi
if [[ -d "$2" ]]; then echo "cache $(stat -c '%u' "$2")"; else echo "cache missing"; fi
if [[ -d "$3" ]]; then echo "app_data $(stat -c '%u' "$3")"; else echo "app_data missing"; fi
if [[ -d "$4" ]]; then echo "span present"; else echo "span missing"; fi
REMOTE
)"
    if grep -qx 'archive present' <<<"$state"; then
        ok "archive present at $archive (read-only to this stack)"
    else
        warn "no market data archive at $archive — is tickvault archiving there?"
    fi
    if grep -qx 'span present' <<<"$state"; then
        ok "SPAN folder present at $span (read-only to this stack)"
    else
        warn "no SPAN folder at $span — create it as the user that fetches the files; a deploy refuses without it"
    fi
    case "$(sed -n 's/^cache //p' <<<"$state")" in
        "$uid")  ok "replay cache present at $cache, owned by uid $uid" ;;
        missing) warn "replay cache $cache does not exist yet"
                 data_fix_hint "$uid" "$cache" ;;
        *)       warn "replay cache $cache is not owned by uid $uid"
                 data_fix_hint "$uid" "$cache" ;;
    esac
    case "$(sed -n 's/^app_data //p' <<<"$state")" in
        "$uid")  ok "app data present at $app_data, owned by uid $uid" ;;
        *)       warn "app data $app_data is missing or not owned by uid $uid"
                 data_fix_hint "$uid" "$app_data" ;;
    esac
}

# data_fix_hint <uid> <dir> — the one command that creates a data folder for the
# containers' uid. install -d leaves anything already inside it untouched.
data_fix_hint() {
    heading 'Run once on the VPS (it asks for your sudo password):'
    printf '     ssh -t %s sudo install -d -o %s -g %s -m 750 %s\n\n' "$SSP_SSH_ALIAS" "$1" "$1" "$2"
}

# provision_fix_hint <user> <dir...> — the one command that unblocks provisioning.
# install -d creates a missing directory and sets the owner and mode of an
# existing one without touching anything inside it.
provision_fix_hint() {
    local user="$1"; shift
    heading 'Run once on the VPS (it asks for your sudo password):'
    printf '     ssh -t %s sudo install -d -o %s -g %s -m 750 %s\n\n' \
        "$SSP_SSH_ALIAS" "$user" "$user" "$*"
}

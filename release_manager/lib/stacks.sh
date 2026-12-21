#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# stacks.sh — the stack registry.
#
# AUTHORITY BOUNDARY
# This file owns stack IDENTITY only: ids, selector resolution, image naming,
# and non-path metadata (compose filename, container names, retention). It owns
# NO paths. Every deployment, backup, log and image path lives in the stack's
# tracked paths.json contract and is read through lib/paths.sh.
#
# One service per repository, so there is exactly one stack. The registry shape
# is kept so a second stack (a staging copy, say) is an edit to these tables.
# ─────────────────────────────────────────────────────────────────────────────

# Set by host_use in lib/hosts.sh, or by an operator targeting a box that is not
# in the host table. Empty fails closed in ssp_ssh_opts.
SSP_SSH_ALIAS="${SSP_SSH_ALIAS:-}"

SSP_STACKS=(strategy_space)

# The VPS-native runtime every bundle carries from stacks/_shared/, so the stack
# directory on the VPS is self-sufficient over nothing but SSH.
# shellcheck disable=SC2034
SSP_SHARED_SCRIPTS=(_ssp_lib.sh _ssp_data_home.sh _ssp_candles.sh _ssp_deploy.sh _ssp_rollback.sh)

# stack_attr <stack> <attr> — echo one non-path attribute, or return 1.
#
#   env            environment name
#   short          short id used in image tags
#   compose        compose filename inside the stack dir
#   version_file   per-stack version filename
#   deploy         native deploy script filename
#   rollback       native rollback script filename
#   guide          guide filename
#   project        compose project name
stack_attr() {
    local stack="$1" attr="$2"
    case "$stack" in
        strategy_space)
            case "$attr" in
                env)          printf 'production\n' ;;
                short)        printf 'app\n' ;;
                compose)      printf 'compose.strategy_space.yml\n' ;;
                version_file) printf 'app-version.json\n' ;;
                deploy)       printf 'strategy_space_deploy.sh\n' ;;
                rollback)     printf 'strategy_space_rollback.sh\n' ;;
                guide)        printf 'APP_GUIDE.md\n' ;;
                project)      printf 'strategy_space\n' ;;
                *) return 1 ;;
            esac ;;
        *) return 1 ;;
    esac
}

is_stack() {
    local s
    for s in "${SSP_STACKS[@]}"; do [[ "$s" == "$1" ]] && return 0; done
    return 1
}

stack_selector_p() {
    case "${1:-}" in
        --app|app|strategy_space) return 0 ;;
        *) return 1 ;;
    esac
}

resolve_stack() {
    case "${1:-}" in
        --app|app|strategy_space) printf 'strategy_space\n' ;;
        *) printf 'Unknown stack selector: %s\n' "${1:-<empty>}" >&2
           printf 'Expected: --app\n' >&2
           return 1 ;;
    esac
}

# stack_images <stack> — one "key:archive" pair per line.
#
# Only images built from this repository are listed, one docker/<key>.Dockerfile
# each. Postgres is upstream: its tag and digest are pinned in the compose file
# and it is pulled on the VPS, so it is neither built nor shipped, and it is not
# versioned with the app.
stack_images() {
    case "$1" in
        strategy_space) printf 'app:app.tar.gz\nworker:worker.tar.gz\nfeed:feed.tar.gz\n' ;;
        *) return 1 ;;
    esac
}

# stack_image_accept <stack> <key> — the lines an image must log when it starts
# with no .env and no market data mounted: the fault it reports, then the proof
# it would serve. The same lines as CI's images job.
stack_image_accept() {
    case "$1:$2" in
        strategy_space:app)
            printf 'configuration incomplete\nserving the dashboard from /app/ui/dist\n' ;;
        strategy_space:worker)
            printf 'worker configuration incomplete\nworker waiting for jobs\n' ;;
        strategy_space:feed)
            printf 'feed configuration incomplete\nserving the market data API on 0.0.0.0:47451\n' ;;
        *) return 1 ;;
    esac
}

# stack_image_tag <stack> <key> <version> — the fully qualified local image tag.
# The VPS-side library builds the same name from paths.json (.image_prefix), so
# the two must agree; paths_validate checks it.
stack_image_tag() {
    local stack="$1" key="$2" version="$3"
    is_stack "$stack" || return 1
    printf 'ssp-%s:%s\n' "$key" "$version"
}

# ── ssh plumbing ────────────────────────────────────────────────────────────
# SSP_SSH_ALIAS and SSP_SSH_KEY are operator-controlled and become ssh argv, so
# they are charset-validated first: an alias like "-oProxyCommand=..." would
# otherwise smuggle an extra option.
ssp_ssh_opts() {
    if [[ -z "$SSP_SSH_ALIAS" ]]; then
        printf 'ssp_ssh_opts: no host selected; pass a host selector or set SSP_SSH_ALIAS\n' >&2
        return 1
    fi
    if [[ ! "$SSP_SSH_ALIAS" =~ ^[A-Za-z0-9._-]+$ || "$SSP_SSH_ALIAS" == -* ]]; then
        printf 'ssp_ssh_opts: unsafe SSP_SSH_ALIAS: %s\n' \
            "$(printf '%s' "$SSP_SSH_ALIAS" | LC_ALL=C tr -d '\000-\010\013-\037\177')" >&2
        return 1
    fi
    SSP_SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=15)
    if [[ -n "${SSP_SSH_KEY:-}" ]]; then
        if [[ ! "$SSP_SSH_KEY" =~ ^[A-Za-z0-9._/~+-]+$ || "$SSP_SSH_KEY" == -* ]]; then
            printf 'ssp_ssh_opts: unsafe SSP_SSH_KEY path\n' >&2
            return 1
        fi
        SSP_SSH_OPTS+=(-i "$SSP_SSH_KEY" -o IdentitiesOnly=yes)
    fi
}

ssp_ssh() {
    ssp_ssh_opts || return 1
    ssh "${SSP_SSH_OPTS[@]}" "$SSP_SSH_ALIAS" "$@"
}

# assert_safe_remote_dir <path> — refuse a path that could be the filesystem
# root or escape by traversal, so a later rm -rf inside it cannot become
# catastrophic. Depth >= 3 means a truncated variable cannot resolve to a
# top-level directory.
assert_safe_remote_dir() {
    local dir="${1:-}" shown depth
    shown="$(printf '%s' "$dir" | LC_ALL=C tr -d '\000-\010\013-\037\177')"
    [[ -n "$dir" ]]                     || { printf 'Refusing empty remote dir\n' >&2; return 1; }
    [[ "$dir" != *".."* ]]              || { printf 'Refusing remote dir with ..: %s\n' "$shown" >&2; return 1; }
    [[ "$dir" =~ ^/[A-Za-z0-9_./-]+$ ]] || { printf 'Refusing unsafe remote dir: %s\n' "$shown" >&2; return 1; }
    depth="$(printf '%s' "${dir//[!\/]/}" | wc -c)"
    (( depth >= 3 )) || { printf 'Refusing shallow remote dir: %s\n' "$shown" >&2; return 1; }
}

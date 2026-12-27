#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# paths.sh — the path contract reader.
#
# stacks/<stack>/paths.json is the SOLE authority for every path a deployment
# touches. Nothing derives a remote path in code; it is read from the contract
# and validated first. A path change is an edit to that JSON file.
#
# The contract is hand-written and tracked in git. It is never generated,
# regenerated or rewritten by any script here — export.sh copies it byte for
# byte, and deploy.sh refuses to ship a bundle whose copy has drifted.
# ─────────────────────────────────────────────────────────────────────────────

PATHS_SCHEMA_REQUIRED=1
PATHS_IMAGE_PREFIX=ssp

# stack_paths_file <stack> — the tracked contract for a stack on the selected
# host. The bundle always carries it as paths.json.
stack_paths_file() {
    local stack="$1" file name=paths.json
    if [[ -n "${SSP_HOST:-}" ]] && declare -F host_attr >/dev/null; then
        name="$(host_attr "$SSP_HOST" paths 2>/dev/null || printf 'paths.json')"
    fi
    file="${RM_DIR:?RM_DIR must be set}/stacks/$stack/$name"
    [[ -f "$file" ]] || { printf 'missing path contract: %s\n' "$file" >&2; return 1; }
    printf '%s\n' "$file"
}

# paths_get <file> <jq-query> — one value, failing on null or absent.
paths_get() {
    local file="$1" query="$2" value
    value="$(jq -r "$query // empty" "$file" 2>/dev/null)" || {
        printf 'cannot read %s from %s\n' "$query" "$file" >&2; return 1; }
    [[ -n "$value" ]] || { printf '%s is null or missing in %s\n' "$query" "$file" >&2; return 1; }
    printf '%s\n' "$value"
}

# paths_get_opt <file> <jq-query> — one value, empty string when absent.
paths_get_opt() {
    jq -r "${2} // empty" "$1" 2>/dev/null || true
}

_paths_absolute_under() {
    local key="$1" value="$2" parent="${3:-}"
    # Contract values are interpolated into single-quoted remote commands, so
    # a quote, a space or a $ here would be an injection on the VPS. Only the
    # plain path alphabet is allowed.
    [[ "$value" =~ ^/[A-Za-z0-9_./-]+$ ]] || { printf '%s has characters outside [A-Za-z0-9_./-]: %s\n' "$key" "$value" >&2; return 1; }
    [[ "$value" == /* ]]     || { printf '%s must be absolute: %s\n' "$key" "$value" >&2; return 1; }
    [[ "$value" != *".."* ]] || { printf '%s must not contain ..: %s\n' "$key" "$value" >&2; return 1; }
    [[ -z "$parent" || "$value" == "$parent"/* ]] || {
        printf '%s must live under %s: %s\n' "$key" "$parent" "$value" >&2; return 1; }
}

# paths_validate <stack> <file> — prove the contract is usable before anything
# acts on it. Fails closed: a malformed contract must never reach the VPS,
# because by then a wrong path is a wrong rm -rf.
paths_validate() {
    local stack="$1" file="$2" schema declared value key

    [[ -f "$file" ]] || { printf 'no such contract: %s\n' "$file" >&2; return 1; }
    jq empty "$file" 2>/dev/null || { printf 'contract is not valid JSON: %s\n' "$file" >&2; return 1; }

    schema="$(jq -r '.schema // 0' "$file")"
    [[ "$schema" == "$PATHS_SCHEMA_REQUIRED" ]] || {
        printf 'contract schema %s, expected %s: %s\n' "$schema" "$PATHS_SCHEMA_REQUIRED" "$file" >&2
        return 1; }

    # Identity check. Binds a contract to one stack so a bundle built for
    # another stack cannot be deployed here even if every path happens to parse.
    declared="$(jq -r '.stack // empty' "$file")"
    [[ "$declared" == "$stack" ]] || {
        printf 'contract declares stack %s, expected %s\n' "${declared:-<none>}" "$stack" >&2
        return 1; }

    # The VPS builds image tags from this prefix and export.sh from
    # stack_image_tag. If they disagree, the deploy loads one tag and compose
    # asks for another.
    value="$(paths_get "$file" .image_prefix)" || return 1
    [[ "$value" == "$PATHS_IMAGE_PREFIX" ]] || {
        printf 'image_prefix is %s, but stacks.sh tags images %s-*\n' "$value" "$PATHS_IMAGE_PREFIX" >&2
        return 1; }

    local root stack_dir
    root="$(paths_get "$file" .vps.root)" || return 1
    stack_dir="$(paths_get "$file" .vps.stack_dir)" || return 1

    # Every path that will be created, written or removed must be absolute and
    # free of traversal. A relative path here would resolve against whatever
    # directory the remote script happened to be in.
    for key in \
        .vps.root .vps.stack_dir .vps.paths_file .vps.images_dir \
        .vps.compose_file .vps.env_file .vps.env_example .vps.version_file \
        .vps.manifest_file .vps.checksums_file .vps.deploy_script \
        .vps.rollback_script .vps.registry .vps.lock_file \
        .backup.root .backup.rollback_root .backup.rollback_images \
        .backup.logs_root .backup.deploy_log .backup.app_log
    do
        value="$(paths_get "$file" "$key")" || return 1
        _paths_absolute_under "$key" "$value" || return 1
    done

    # The stack dir must sit under the root, or archiving and pruning would
    # reach outside the tree this contract owns.
    [[ "$stack_dir" == "$root"/* ]] || {
        printf 'stack_dir %s is not under root %s\n' "$stack_dir" "$root" >&2; return 1; }

    for key in .vps.compose_name .vps.version_name .vps.app_container \
               .vps.compose_project .vps.docker \
               .environment .short
    do
        value="$(paths_get "$file" "$key")" || return 1
        [[ "$value" =~ ^[A-Za-z0-9_.-]+$ ]] || {
            printf '%s must be a plain name [A-Za-z0-9_.-]: %s\n' "$key" "$value" >&2; return 1; }
    done
    for key in .database.container .database.service .vps.placeholder_container; do
        value="$(paths_get_opt "$file" "$key")"
        [[ -z "$value" || "$value" =~ ^[A-Za-z0-9_.-]+$ ]] || {
            printf '%s must be a plain name [A-Za-z0-9_.-]: %s\n' "$key" "$value" >&2; return 1; }
    done

    # At least one image, each with a key and an archive filename. The archive
    # is a bare filename: it is joined onto images_dir and onto the rollback
    # directory, so a path separator here would escape both.
    local count
    count="$(jq -r '.images | length' "$file" 2>/dev/null || echo 0)"
    (( count >= 1 )) || { printf 'contract declares no images\n' >&2; return 1; }
    while IFS=$'\t' read -r key value; do
        [[ -n "$key" ]]        || { printf 'image entry with no key\n' >&2; return 1; }
        [[ -n "$value" ]]      || { printf 'image %s has no archive\n' "$key" >&2; return 1; }
        [[ "$value" != */* ]]  || { printf 'image archive must be a bare filename: %s\n' "$value" >&2; return 1; }
    done < <(jq -r '.images[] | [.key, .archive] | @tsv' "$file")

    local mode
    mode="$(paths_get "$file" .health.mode)" || return 1
    case "$mode" in
        container|http) : ;;
        *) printf 'health.mode must be container or http, got %s\n' "$mode" >&2; return 1 ;;
    esac
    if [[ "$mode" == http ]]; then
        count="$(jq -r '.health.http_urls | length' "$file" 2>/dev/null || echo 0)"
        (( count >= 1 )) || { printf 'health.http_urls declares no URL\n' >&2; return 1; }
        # The probe runs on the VPS itself. Anything but loopback would either
        # leave the box or depend on the tunnel, and the tunnel is not what the
        # gate is meant to measure.
        while IFS= read -r value; do
            [[ "$value" =~ ^http://127\.0\.0\.1:[0-9]+/[A-Za-z0-9_/-]*$ ]] || {
                printf 'health.http_urls must be loopback URLs: %s\n' "$value" >&2; return 1; }
        done < <(jq -r '.health.http_urls[]' "$file")
    fi

    local keep
    keep="$(paths_get "$file" .retention.keep_releases)" || return 1
    [[ "$keep" =~ ^[0-9]+$ ]] && (( keep >= 1 )) || {
        printf 'retention.keep_releases must be a positive integer\n' >&2; return 1; }

    # When a database is declared, a deploy takes a dump before it changes
    # anything, and the section must be complete: a dump written to a wrong path
    # is a backup nobody can find on the day it is needed.
    if [[ "$(paths_get_opt "$file" .database.enabled)" == "true" ]]; then
        paths_get "$file" .database.container >/dev/null || return 1
        paths_get "$file" .database.service >/dev/null || return 1
        value="$(paths_get "$file" .database.dump_dir)" || return 1
        _paths_absolute_under .database.dump_dir "$value" "$(paths_get "$file" .backup.root)" || return 1
        keep="$(paths_get "$file" .database.keep_dumps)" || return 1
        [[ "$keep" =~ ^[0-9]+$ ]] && (( keep >= 1 )) || {
            printf 'database.keep_dumps must be a positive integer\n' >&2; return 1; }
    fi

    # The edge is a Cloudflare Tunnel run by systemd on the host, outside this
    # stack. It is declared so the deploy can warn when it is down, never so it
    # can manage it.
    if [[ -n "$(paths_get_opt "$file" .edge.mode)" ]]; then
        [[ "$(paths_get "$file" .edge.mode)" == cloudflare_tunnel ]] || {
            printf 'edge.mode must be cloudflare_tunnel\n' >&2; return 1; }
        paths_get "$file" .edge.systemd_unit >/dev/null || return 1
        value="$(paths_get "$file" .edge.origin_url)" || return 1
        [[ "$value" == http://127.0.0.1:* ]] || {
            printf 'edge.origin_url must be a loopback URL: %s\n' "$value" >&2; return 1; }
    fi

    paths_validate_data "$file"
}

# paths_validate_data <file> — the market data the app reads and the cache it
# writes. They sit outside this stack's roots on purpose: the archive belongs to
# tickvault (market_data_dwndr), span_root holds NSE's SPAN files as the operator's
# script stores them (ANA-20), rates_root the repo-rate tool's changes.json and
# observations.jsonl (ENG-8, D76), and the cache is shared by every replay. They are
# never created, pruned or removed by a script here; the operator makes the
# cache once with sudo (docs/manual/containers-and-deployment.md). app_data holds
# the registry and every user's results; the operator makes it once too, for the
# containers' uid. candles_root is the FYERS downloader's OHLC root (tools/fyers),
# beonedge's, which the app reads as other (E2 T4).
# market_root, registry_root and lots_root are the market data's own folders on
# the market-data drive (DEP-12), mounted inside /app/data; the deploy makes them,
# or moves them there from app_data once.
paths_validate_data() {
    local file="$1" archive span rates cache app_data candles recorder uid key
    archive="$(paths_get "$file" .data.archive_root)" || return 1
    span="$(paths_get "$file" .data.span_root)" || return 1
    rates="$(paths_get "$file" .data.rates_root)" || return 1
    cache="$(paths_get "$file" .data.cache_root)" || return 1
    app_data="$(paths_get "$file" .data.app_data)" || return 1
    _paths_absolute_under .data.archive_root "$archive" || return 1
    _paths_absolute_under .data.span_root "$span" || return 1
    _paths_absolute_under .data.rates_root "$rates" || return 1
    _paths_absolute_under .data.cache_root "$cache" || return 1
    _paths_absolute_under .data.app_data "$app_data" "$(paths_get "$file" .vps.root)" || return 1

    # The stack directory is rewritten by every ship, so results must not live
    # inside it.
    local stack_dir
    stack_dir="$(paths_get "$file" .vps.stack_dir)" || return 1
    [[ "$app_data" != "$stack_dir" && "$app_data" != "$stack_dir"/* ]] || {
        printf 'data.app_data must not sit inside the stack directory: %s\n' "$app_data" >&2
        return 1; }

    [[ "$span" != "$cache" && "$span" != "$cache"/* ]] || {
        printf 'data.span_root must not sit inside the cache: %s\n' "$span" >&2
        return 1; }

    candles="$(paths_get_opt "$file" .data.candles_root)"
    if [[ -n "$candles" ]]; then
        _paths_absolute_under .data.candles_root "$candles" || return 1
        [[ "$candles" != "$cache" && "$candles" != "$cache"/* ]] || {
            printf 'data.candles_root must not sit inside the cache: %s\n' "$candles" >&2
            return 1; }
    fi

    # The archive is mounted read-only, but the two must not nest either way: a
    # cache inside the archive would write into tickvault's tree, and an archive
    # inside the cache would be evicted by the cache's own budget.
    [[ "$cache" != "$archive" && "$cache" != "$archive"/* && "$archive" != "$cache"/* ]] || {
        printf 'data.cache_root and data.archive_root must not nest: %s, %s\n' "$cache" "$archive" >&2
        return 1; }

    paths_validate_data_home "$file" "$stack_dir" "$app_data" "$archive" "$span" "$cache" || return 1
    paths_validate_rates "$file" "$rates" "$stack_dir" "$app_data" "$archive" "$span" "$cache" || return 1

    # tickvault's running folder (PRJ-31): three folders inside it are mounted
    # read-only, so nothing the app writes may share a tree with it.
    recorder="$(paths_get "$file" .data.recorder_root)" || return 1
    _paths_absolute_under .data.recorder_root "$recorder" || return 1
    for key in .vps.stack_dir .data.app_data .data.cache_root .data.market_root .data.registry_root .data.lots_root; do
        _paths_apart .data.recorder_root "$recorder" "$key" "$(paths_get "$file" "$key")" || return 1
    done

    # tickvault writes its archive as uid 10001 mode 0600, so only that uid can
    # read it. The app container runs as the same uid; a mismatch would deploy
    # cleanly and then fail on the first file it opens.
    uid="$(paths_get "$file" .data.uid)" || return 1
    [[ "$uid" =~ ^[0-9]+$ ]] && (( uid > 0 )) || {
        printf 'data.uid must be a positive integer (never root): %s\n' "$uid" >&2; return 1; }
}

# _paths_apart <key> <path> <other key> <other> — neither is the other or inside it.
_paths_apart() {
    [[ "$2" != "$4" && "$2" != "$4"/* && "$4" != "$2"/* ]] || {
        printf '%s and %s must not nest: %s, %s\n' "$1" "$3" "$2" "$4" >&2; return 1; }
}

# paths_validate_rates <file> <rates> <stack_dir> <app_data> <archive> <span> <cache> —
# the tool's folder is mounted read-only on its own, so it shares a tree with no
# other folder: nothing the app writes may land in it, and it is never inside
# the archive, the SPAN files, the replay store or the market data's folders.
paths_validate_rates() {
    local file="$1" rates="$2" key
    _paths_apart .data.rates_root "$rates" .vps.stack_dir "$3" || return 1
    _paths_apart .data.rates_root "$rates" .data.app_data "$4" || return 1
    _paths_apart .data.rates_root "$rates" .data.archive_root "$5" || return 1
    _paths_apart .data.rates_root "$rates" .data.span_root "$6" || return 1
    _paths_apart .data.rates_root "$rates" .data.cache_root "$7" || return 1
    for key in .data.market_root .data.registry_root .data.lots_root; do
        _paths_apart .data.rates_root "$rates" "$key" "$(paths_get "$file" "$key")" || return 1
    done
}

# paths_validate_data_home <file> <stack_dir> <app_data> <archive> <span> <cache> —
# each folder is mounted writable inside /app/data, so none may share a tree with
# another, with the app data it is moved out of, with the stack directory every
# ship rewrites, or with the archive, the SPAN files or the replay store.
paths_validate_data_home() {
    local file="$1" key value other
    local -A roots=()
    for key in .data.market_root .data.registry_root .data.lots_root; do
        value="$(paths_get "$file" "$key")" || return 1
        _paths_absolute_under "$key" "$value" || return 1
        _paths_apart "$key" "$value" .vps.stack_dir "$2" || return 1
        _paths_apart "$key" "$value" .data.app_data "$3" || return 1
        _paths_apart "$key" "$value" .data.archive_root "$4" || return 1
        _paths_apart "$key" "$value" .data.span_root "$5" || return 1
        _paths_apart "$key" "$value" .data.cache_root "$6" || return 1
        for other in "${!roots[@]}"; do
            _paths_apart "$key" "$value" "$other" "${roots[$other]}" || return 1
        done
        roots[$key]="$value"
    done
}

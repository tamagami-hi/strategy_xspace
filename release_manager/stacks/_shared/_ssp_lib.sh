#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_lib.sh — shared VPS-native runtime library.
#
# Runs ON THE VPS. Sourced by the native deploy and rollback scripts. Everything
# it does is driven by paths.json, so one implementation serves every stack and
# they cannot drift apart.
#
# `docker`, never `sudo docker`: the deploy user is in the docker group.
#
# THIS BOX IS SHARED. It also runs the boe-*, market-data-*, cbl-* and aie-*
# services, and market-data-* (tickvault) writes the archive this stack reads.
# Every docker command here is scoped to this stack's compose project, its own
# container names or its own image tags. Nothing here prunes images, volumes or
# networks globally, and nothing may: `docker system prune` on this host would
# reach another team's rollback images.
# ─────────────────────────────────────────────────────────────────────────────

if [[ -t 1 ]]; then
    _c_rst=$'\033[0m'; _c_bold=$'\033[1m'; _c_dim=$'\033[2m'
    _c_red=$'\033[31m'; _c_grn=$'\033[32m'; _c_ylw=$'\033[33m'; _c_cyn=$'\033[36m'
else
    _c_rst=''; _c_bold=''; _c_dim=''; _c_red=''; _c_grn=''; _c_ylw=''; _c_cyn=''
fi

declare -A P=()
SSP_LOG_FILE=''
SSP_VERSION_FOR_COMPOSE=''

step() { printf '\n%s→%s %s\n' "$_c_cyn" "$_c_rst" "$1"; log "STEP $1"; }
ok()   { printf '   %s✓%s %s\n' "$_c_grn" "$_c_rst" "$1"; log "OK $1"; }
warn() { printf '   %s!%s %s\n' "$_c_ylw" "$_c_rst" "$1" >&2; log "WARN $1"; }
info() { printf '     %s%s%s\n' "$_c_dim" "$1" "$_c_rst"; log "INFO $1"; }
die()  { printf '   %s✗%s %s\n' "$_c_red" "$_c_rst" "$1" >&2; log "FAIL $1"; exit 1; }
title() { printf '\n%s═══ %s ═══%s\n' "$_c_bold" "$1" "$_c_rst"; }

# ssp_confirm <question> <the refusal without a terminal> — status 0 on a yes.
ssp_confirm() {
    local reply
    [[ -t 0 ]] || die "$2"
    printf '\n%s  ➜ %s [y/N] %s' "$_c_bold" "$1" "$_c_rst"
    read -r reply || reply=''
    [[ "$reply" == [yY] || "$reply" == [yY][eE][sS] ]]
}

log() {
    [[ -n "$SSP_LOG_FILE" ]] || return 0
    printf '%s %s\n' "$(date -Is)" "$1" >> "$SSP_LOG_FILE" 2>/dev/null || true
}

require_cmds() {
    local c
    for c in "$@"; do command -v "$c" >/dev/null || die "$c is required on this host"; done
}

# ── contract ────────────────────────────────────────────────────────────────
# ssp_load_paths <paths.json> — read the contract into P[].
#
# Read once into an associative array so a later step cannot re-read a file that
# changed underneath it mid-deploy.
ssp_load_paths() {
    local file="$1" key value
    [[ -f "$file" ]] || die "path contract missing: $file"
    require_cmds jq
    jq empty "$file" 2>/dev/null || die "path contract is not valid JSON: $file"

    [[ "$(jq -r '.schema // 0' "$file")" == "1" ]] || die "unsupported path contract schema"

    while IFS=$'\t' read -r key value; do
        P["$key"]="$value"
    done < <(jq -r '
        {
          stack: .stack, environment: .environment, short: .short,
          image_prefix: .image_prefix,
          root: .vps.root, stack_dir: .vps.stack_dir,
          images_dir: .vps.images_dir,
          compose_file: .vps.compose_file, compose_name: .vps.compose_name,
          env_file: .vps.env_file, env_example: .vps.env_example,
          version_file: .vps.version_file, version_name: .vps.version_name,
          manifest_file: .vps.manifest_file, checksums_file: .vps.checksums_file,
          registry: .vps.registry,
          docker: .vps.docker, app_container: .vps.app_container,
          placeholder: (.vps.placeholder_container // ""),
          compose_project: .vps.compose_project, lock_file: .vps.lock_file,
          backup_root: .backup.root,
          rollback_root: .backup.rollback_root,
          rollback_images: .backup.rollback_images,
          logs_root: .backup.logs_root,
          deploy_log: .backup.deploy_log, app_log: .backup.app_log,
          db_enabled: (.database.enabled // false | tostring),
          db_container: (.database.container // ""),
          db_service: (.database.service // ""),
          db_dump_dir: (.database.dump_dir // ""),
          db_keep: (.database.keep_dumps // 0 | tostring),
          health_mode: .health.mode,
          health_http_urls: ((.health.http_urls // []) | join(" ")),
          health_settle: (.health.settle_seconds // 20 | tostring),
          health_log_pattern: (.health.log_pattern // ""),
          edge_unit: (.edge.systemd_unit // ""),
          edge_origin: (.edge.origin_url // ""),
          keep_releases: (.retention.keep_releases | tostring),
          data_archive: .data.archive_root,
          data_span: .data.span_root,
          data_rates: .data.rates_root,
          data_candles: .data.candles_root,
          data_recorder: .data.recorder_root,
          data_cache: .data.cache_root,
          data_app: .data.app_data,
          data_market: .data.market_root,
          data_registry: .data.registry_root,
          data_lots: .data.lots_root,
          data_uid: (.data.uid | tostring)
        } | to_entries[] | [.key, (.value // "")] | @tsv' "$file")

    [[ -n "${P[stack_dir]}" ]] || die "contract has no vps.stack_dir"
    ssp_assert_safe_dir "${P[stack_dir]}"
    ssp_assert_safe_dir "${P[rollback_images]}"
    ssp_assert_safe_dir "${P[data_market]}"
    ssp_assert_safe_dir "${P[data_registry]}"
    ssp_assert_safe_dir "${P[data_lots]}"
    [[ "${P[db_enabled]}" != true ]] || ssp_assert_safe_dir "${P[db_dump_dir]}"
}

# Refuse a path that could be the filesystem root or escape by traversal. The
# rollback and dump trees get pruned, so this is load-bearing.
ssp_assert_safe_dir() {
    local dir="${1:-}" depth
    [[ -n "$dir" ]]                     || die "refusing an empty path"
    [[ "$dir" == /* ]]                  || die "refusing a relative path: $dir"
    [[ "$dir" != *".."* ]]              || die "refusing a path with ..: $dir"
    [[ "$dir" =~ ^/[A-Za-z0-9_./-]+$ ]] || die "refusing an unsafe path: $dir"
    depth="$(printf '%s' "${dir//[!\/]/}" | wc -c)"
    (( depth >= 3 )) || die "refusing a shallow path: $dir"
}

docker_bin() { printf '%s\n' "${P[docker]:-docker}"; }

# ssp_inspect <container> <format> — one field, or nothing and status 1 when
# the container does not exist. Not "inspect || echo missing": for a missing
# container docker prints an empty line before failing, which gives a value
# of newline + "missing" that matched nothing (the first deploy refused on it).
ssp_inspect() {
    local out
    out="$("$(docker_bin)" inspect -f "$2" "$1" 2>/dev/null)" || return 1
    printf '%s' "$out"
}

ssp_image_tag() { printf '%s-%s:%s\n' "${P[image_prefix]}" "$1" "$2"; }

# ssp_use_version <version> — the release every later compose call starts.
ssp_use_version() { SSP_VERSION_FOR_COMPOSE="$1"; }

# compose <args...> — docker compose, always with this stack's project and file.
#
# The data mounts and the container uid come from the contract, so paths.json
# stays the only place a path is written; the compose file refuses to start
# without them. Compose itself reads .env from the stack directory and hands each
# container only the keys its service names; nothing here looks inside it.
compose() {
    ( cd "${P[stack_dir]}" && \
      SSP_VERSION="${SSP_VERSION_FOR_COMPOSE:?SSP_VERSION_FOR_COMPOSE not set}" \
      SSP_ARCHIVE_ROOT="${P[data_archive]}" \
      SSP_SPAN_ROOT="${P[data_span]}" \
      SSP_RATES_ROOT="${P[data_rates]}" \
      SSP_CANDLES_ROOT="${P[data_candles]:-}" \
      SSP_RECORDER_ROOT="${P[data_recorder]:-}" \
      SSP_CACHE_ROOT="${P[data_cache]}" \
      SSP_APP_DATA_ROOT="${P[data_app]}" \
      SSP_MARKET_ROOT="${P[data_market]}" \
      SSP_REGISTRY_ROOT="${P[data_registry]}" \
      SSP_LOTS_ROOT="${P[data_lots]}" \
      SSP_UID="${P[data_uid]}" \
      "$(docker_bin)" compose \
        --project-name "${P[compose_project]}" \
        --file "${P[compose_file]}" "$@" )
}

# ── locking ─────────────────────────────────────────────────────────────────
# One lock shared by deploy and rollback, so the two can never interleave.
ssp_lock() {
    require_cmds flock
    exec {SSP_LOCK_FD}>"${P[lock_file]}" \
        || die "cannot open lock file ${P[lock_file]}"
    flock -n "$SSP_LOCK_FD" \
        || die "another deploy or rollback holds ${P[lock_file]}"
    ok "acquired ${P[lock_file]}"
}

# ── logging ─────────────────────────────────────────────────────────────────
ssp_open_log() {
    local kind="$1" dir
    case "$kind" in
        deploy) dir="${P[deploy_log]}" ;;
        *)      dir="${P[app_log]}" ;;
    esac
    mkdir -p "$dir" 2>/dev/null || true
    SSP_LOG_FILE="$dir/$(date -u +%Y%m%dT%H%M%SZ)-$kind.log"
    : > "$SSP_LOG_FILE" 2>/dev/null || SSP_LOG_FILE=''
    [[ -n "$SSP_LOG_FILE" ]] && ok "logging to $SSP_LOG_FILE"
}

# ── preconditions ───────────────────────────────────────────────────────────
ssp_assert_writable() {
    local dir
    for dir in "$@"; do
        [[ -n "$dir" ]] || continue
        mkdir -p "$dir" 2>/dev/null || die "cannot create $dir"
        [[ -w "$dir" ]] || die "not writable: $dir"
    done
}

ssp_assert_backup_tree() {
    ssp_assert_writable "${P[backup_root]}" "${P[rollback_root]}" \
                       "${P[rollback_images]}" "${P[logs_root]}" \
                       "${P[deploy_log]}" "${P[app_log]}"
    if [[ "${P[db_enabled]}" == true ]]; then
        ssp_assert_writable "${P[db_dump_dir]}"
        # Dumps hold every stored strategy and result. Not for other users on
        # a shared box.
        chmod 700 "${P[db_dump_dir]}" 2>/dev/null || warn "could not restrict ${P[db_dump_dir]} to 700"
    fi
    ok "backup and log tree writable"
}

# ssp_assert_space <dir> <need MiB>
ssp_assert_space() {
    local dir="$1" need="$2" avail
    avail="$(df -BM --output=avail "$dir" 2>/dev/null | tail -n1 | tr -dc '0-9')"
    [[ -n "$avail" ]] || { warn "cannot determine free space on $dir"; return 0; }
    (( avail >= need )) || die "insufficient space on $dir: ${avail}MiB free, need ${need}MiB"
    info "$dir has ${avail}MiB free (need ${need}MiB)"
}

# Twice the incoming archive size, so the outgoing release can be archived
# alongside it before the new one is loaded.
ssp_required_space_mib() {
    local total=0
    if [[ -d "${P[images_dir]}" ]]; then
        total="$(du -sm "${P[images_dir]}" 2>/dev/null | cut -f1 || echo 0)"
    fi
    printf '%s\n' "$(( total * 2 + 512 ))"
}

ssp_assert_docker() {
    "$(docker_bin)" info >/dev/null 2>&1 || die "docker is not usable by $(id -un)"
    "$(docker_bin)" compose version >/dev/null 2>&1 || die "docker compose plugin missing"
    ok "docker and compose available"
}

# The app will not start usefully without credentials, so a missing env file is
# worth failing fast on. That is the ONLY thing this checks.
#
# .env belongs entirely to the operator. Nothing in this pipeline reads its
# contents, writes it, changes its mode, or deletes it: deploy.sh excludes it
# from rsync and runs without --delete, and no script greps it. Only Docker
# Compose reads it, as the project's .env, when it starts the containers.
ssp_assert_env() {
    [[ -e "${P[env_file]}" ]] \
        || die "missing ${P[env_file]} — place it yourself, then redeploy"
    ok "env file present (contents not inspected)"
}

# ssp_assert_owned_by_app <what> <dir> — a folder the containers write must exist
# and belong to their uid. Docker would make a missing one as root.
ssp_assert_owned_by_app() {
    local what="$1" dir="$2" owner
    [[ -d "$dir" ]] \
        || die "$what missing: $dir — run: sudo install -d -o ${P[data_uid]} -g ${P[data_uid]} -m 750 $dir"
    owner="$(stat -c '%u' "$dir" 2>/dev/null || echo '?')"
    [[ "$owner" == "${P[data_uid]}" ]] \
        || die "$what $dir belongs to uid $owner, the containers run as ${P[data_uid]}"
}

# ssp_assert_data_mounts — the archive must exist, and the cache and the app data
# must belong to the containers' uid. None is created or repaired here: the
# archive is tickvault's, and fixing an owner needs the operator's sudo. The deploy
# user cannot read the archive's files (uid 10001, mode 0600), so readability is
# proved by the app at start, not here.
ssp_assert_data_mounts() {
    [[ -d "${P[data_archive]}" ]] || die "market data archive missing: ${P[data_archive]}"
    ssp_assert_owned_by_app "replay cache" "${P[data_cache]}"
    ssp_assert_owned_by_app "app data" "${P[data_app]}"
    ok "archive present, replay cache and app data owned by uid ${P[data_uid]}"
}

# ssp_mounts_span <compose file> — whether that release mounts the SPAN folder.
# The releases before C2 mount none, so none is asked of them.
ssp_mounts_span() { [[ -f "$1" ]] && grep -q 'SSP_SPAN_ROOT' "$1"; }

# ssp_assert_span_folder — before a deploy or a reload. The SPAN files are the
# operator's script's, so the folder is never made here, and docker would make a
# missing one as root, where that script could no longer write.
ssp_assert_span_folder() {
    ssp_mounts_span "${P[compose_file]}" || return 0
    [[ -d "${P[data_span]}" ]] \
        || die "SPAN folder missing: ${P[data_span]} — as the user that fetches the files, run: mkdir -p ${P[data_span]}"
    ok "SPAN folder present"
}

# ssp_warn_span_folder <compose file> — a rollback is never refused for the SPAN
# folder: the release it restores may mount none.
ssp_warn_span_folder() {
    ssp_mounts_span "$1" || return 0
    [[ -d "${P[data_span]}" ]] && return 0
    warn "SPAN folder missing: ${P[data_span]} — docker will make it as root, and the user that fetches the files must own it again"
}

# ssp_mounts_rates <compose file> — whether that release mounts the repo-rate
# tool's folder. The releases before D76 mount none, so none is asked of them.
ssp_mounts_rates() { [[ -f "$1" ]] && grep -q 'SSP_RATES_ROOT' "$1"; }

# ssp_assert_rates_folder — before a deploy or a reload. The folder is the
# repo-rate tool's (tools/repo-rate), so it is never made here, and docker would
# make a missing one as root, where the tool could no longer write.
ssp_assert_rates_folder() {
    ssp_mounts_rates "${P[compose_file]}" || return 0
    [[ -d "${P[data_rates]}" ]] \
        || die "rates folder missing: ${P[data_rates]} — as the user that runs tools/repo-rate, run: mkdir -p ${P[data_rates]}"
    ok "rates folder present"
}

# ssp_warn_rates_folder <compose file> — a rollback is never refused for the
# rates folder: the release it restores may mount none.
ssp_warn_rates_folder() {
    ssp_mounts_rates "$1" || return 0
    [[ -d "${P[data_rates]}" ]] && return 0
    warn "rates folder missing: ${P[data_rates]} — docker will make it as root, and the user that runs tools/repo-rate must own it again"
}

# ssp_assert_recorder_folders — before a deploy or a reload of a release that
# mounts tickvault's running day (PRJ-31). The three folders are tickvault's own,
# so none is ever made here. A rollback asks for none: compose refuses a missing
# folder by itself, and makes none.
ssp_assert_recorder_folders() {
    grep -qs 'SSP_RECORDER_ROOT' "${P[compose_file]}" || return 0
    local folder
    for folder in INDICES INDICES_FnO _instruments; do
        [[ -d "${P[data_recorder]}/$folder" ]] \
            || die "recorder folder missing: ${P[data_recorder]}/$folder — tickvault makes it; nothing here does"
    done
    ok "recorder folders present"
}

# SSP_SPAN_READ — the newest day is listed and its first file read: 3, no file yet;
# any other status, something it may not read.
SSP_SPAN_READ='[ -e /data/span/nse ] || exit 3
days="$(ls /data/span/nse)" || exit 1
day="$(printf "%s\n" "$days" | sort | tail -n 1)"
[ -n "$day" ] || exit 3
files="$(ls "/data/span/nse/$day")" || exit 1
file="$(printf "%s\n" "$files" | grep "spn" | sort | head -n 1)"
[ -n "$file" ] || exit 3
head -c 1 "/data/span/nse/$day/$file" > /dev/null || exit 1'

# ssp_check_span_readable <version> — the app runs as its own uid, which owns none
# of the SPAN files, so whether it can list the folder and read a file is asked as
# that uid, in a throwaway container. A warning, never a refusal: what it cannot
# read is unreadable on a margin's page, and everything else works.
ssp_check_span_readable() {
    local status=0
    ssp_mounts_span "${P[compose_file]}" || return 0
    "$(docker_bin)" run --rm --pull never --name ssp-check-span --network none \
        --user "${P[data_uid]}:${P[data_uid]}" --read-only --cap-drop ALL \
        --security-opt no-new-privileges:true --entrypoint sh \
        -v "${P[data_span]}:/data/span:ro" "$(ssp_image_tag app "$1")" -c "$SSP_SPAN_READ" \
        > /dev/null 2>&1 || status=$?
    case "$status" in
        0) ok "uid ${P[data_uid]} can read the SPAN files" ;;
        3) warn "no SPAN file yet under ${P[data_span]}/nse — every margin reads unknown until one is stored" ;;
        *) warn "uid ${P[data_uid]} cannot read the SPAN files under ${P[data_span]} — margins will read unreadable" ;;
    esac
}

# ssp_prepare_app_data <version> — the market data folders (_ssp_data_home.sh) are
# mounted inside /app/data, and docker would make a missing mount point there as
# root. The deploy user cannot enter app_data (uid 10001, mode 750), so the points
# are made from inside, as that uid, in a throwaway container. Where the app data
# still holds the old copies, they are the points, and nothing changes.
ssp_prepare_app_data() {
    "$(docker_bin)" run --rm --pull never --name ssp-prepare-app-data --network none \
        --user "${P[data_uid]}:${P[data_uid]}" --read-only --cap-drop ALL \
        --security-opt no-new-privileges:true --entrypoint mkdir \
        -v "${P[data_app]}:/app/data" "$(ssp_image_tag app "$1")" \
        -p /app/data/market /app/data/registry /app/data/lots || {
        warn "could not make the mount points in ${P[data_app]} as uid ${P[data_uid]}"
        return 1
    }
    ok "mount points present in the app data for uid ${P[data_uid]}"
}

# ssp_stop_data_services — before the market data folders are moved, so nothing
# holds them open or writes them during the copy.
ssp_stop_data_services() {
    compose stop app worker feed || return 1
    ok "app, worker and feed stopped for the move"
}

# ssp_pull_database_image — before the placeholder goes, so a registry that cannot
# be reached stops the deploy with nothing changed. The image is pinned in the
# compose file; --policy missing makes this a no-op once it is here.
ssp_pull_database_image() {
    [[ "${P[db_enabled]}" == true ]] || return 0
    compose pull --quiet --policy missing "${P[db_service]}" \
        || die "could not pull the ${P[db_service]} image; nothing was changed"
    ok "${P[db_service]} image present"
}

# ssp_remove_placeholder — until the first deploy a placeholder page holds the
# app's port, so the hostname shows a page instead of a 502. It is no part of the
# compose project, so compose would only collide with it on the port.
ssp_remove_placeholder() {
    local name="${P[placeholder]}"
    [[ -n "$name" ]] || return 0
    ssp_inspect "$name" '{{.Id}}' >/dev/null || return 0
    "$(docker_bin)" stop "$name" >/dev/null || die "could not stop $name"
    "$(docker_bin)" rm "$name" >/dev/null || die "could not remove $name"
    ok "$name stopped and removed"
}

ssp_validate_compose() {
    compose config --quiet >/dev/null 2>&1 || {
        compose config --quiet 2>&1 | tail -20 >&2
        die "compose file is not valid for this release"
    }
    ok "compose file validates"
}

# ── version bookkeeping ─────────────────────────────────────────────────────
ssp_current_version() {
    [[ -f "${P[version_file]}" ]] || return 0
    jq -r '.version // empty' "${P[version_file]}" 2>/dev/null || true
}

ssp_incoming_version() {
    [[ -f "${P[manifest_file]}" ]] || die "manifest.json missing — has deploy.sh shipped a bundle?"
    local v; v="$(jq -r '.version // empty' "${P[manifest_file]}" 2>/dev/null || true)"
    [[ -n "$v" ]] || die "manifest.json has no version"
    printf '%s\n' "$v"
}

# ssp_write_version <version> <previous> <status> [attempted]
#
# A failed deploy must not rewrite history: .version keeps pointing at what is
# actually running and the failed release is recorded separately, so a retry is
# never told the failed version is already deployed.
ssp_write_version() {
    local version="$1" previous="$2" status="$3" attempted="${4:-}" tmp
    tmp="$(mktemp "${P[version_file]}.XXXXXX")" || die "cannot write version file"
    jq -n --arg v "$version" --arg p "$previous" --arg s "$status" \
          --arg a "$attempted" --arg at "$(date -Is)" --arg stack "${P[stack]}" \
        '{stack: $stack, version: $v, previous: $p, status: $s,
          last_attempted: $a, updated_at: $at}' > "$tmp" \
        || die "cannot serialise version file"
    mv "$tmp" "${P[version_file]}"
    ok "recorded $status: ${version:-<none>}"
}

ssp_update_registry() {
    local version="$1" tmp
    [[ -n "${P[registry]}" ]] || return 0
    [[ -s "${P[registry]}" ]] || printf '{}\n' > "${P[registry]}" 2>/dev/null || return 0
    tmp="$(mktemp "${P[registry]}.XXXXXX")" || return 0
    if jq --arg stack "${P[stack]}" --arg v "$version" --arg at "$(date -Is)" \
          '.[$stack] = {version: $v, deployed_at: $at}' "${P[registry]}" > "$tmp"; then
        mv "$tmp" "${P[registry]}"
    else
        rm -f "$tmp"
    fi
}

# ── images ──────────────────────────────────────────────────────────────────
# ssp_images — one "key<TAB>archive" line per declared image.
ssp_images() {
    jq -r '.images[] | [.key, .archive] | @tsv' "${P[paths_file]:-${P[stack_dir]}/paths.json}"
}

ssp_verify_checksums() {
    [[ -f "${P[checksums_file]}" ]] || die "checksums.sha256 missing"
    ( cd "${P[stack_dir]}" && sha256sum -c --quiet "${P[checksums_file]}" ) \
        || die "checksum verification failed — the upload is corrupt, re-ship"
    ok "checksums verified on arrival"
}

# ssp_archive_current_images <dest> <version>
#
# Saves the running images and the compose file that started them, so a rollback
# restores a matched pair rather than an old image under a new compose.
ssp_archive_current_images() {
    local dest="$1" version="$2" key archive tag
    ssp_assert_writable "$dest"
    while IFS=$'\t' read -r key archive; do
        tag="$(ssp_image_tag "$key" "$version")"
        if ! "$(docker_bin)" image inspect "$tag" >/dev/null 2>&1; then
            warn "running image $tag not present locally — cannot archive it"
            continue
        fi
        if [[ -f "$dest/$archive" ]]; then
            info "already archived: $archive"
            continue
        fi
        "$(docker_bin)" save "$tag" | gzip -n > "$dest/$archive" \
            || die "failed to archive $tag"
        info "archived $archive"
    done < <(ssp_images)
    [[ -f "${P[compose_file]}" ]] && cp "${P[compose_file]}" "$dest/${P[compose_name]}"
    ( cd "$dest" && find . -maxdepth 1 -type f ! -name checksums.sha256 -print0 \
        | sort -z | xargs -0 -r sha256sum > checksums.sha256 ) || true
    ok "outgoing release archived to $dest"
}

ssp_load_images() {
    local archive path
    while IFS=$'\t' read -r _ archive; do
        path="${P[images_dir]}/$archive"
        [[ -f "$path" ]] || die "image archive missing: $path"
        gzip -dc "$path" | "$(docker_bin)" image load >/dev/null \
            || die "failed to load $archive"
        info "loaded $archive"
    done < <(ssp_images)
    ok "images loaded"
}

ssp_assert_images_present() {
    local version="$1" key archive tag
    while IFS=$'\t' read -r key archive; do
        tag="$(ssp_image_tag "$key" "$version")"
        "$(docker_bin)" image inspect "$tag" >/dev/null 2>&1 \
            || die "image $tag is not present after load"
    done < <(ssp_images)
    ok "expected image tags present for $version"
}

ssp_rollback_verify() {
    local dir="$1"
    [[ -d "$dir" ]] || die "no rollback archive at $dir"
    [[ -f "$dir/checksums.sha256" ]] || { warn "rollback archive has no checksums"; return 0; }
    ( cd "$dir" && sha256sum -c --quiet checksums.sha256 ) \
        || die "rollback archive at $dir failed checksum verification"
    ok "rollback archive verified"
}

# ── database ────────────────────────────────────────────────────────────────
# ssp_dump_database <label> — a pg_dump taken before anything changes.
#
# The database holds what cannot be re-derived from the archive: accounts, saved
# strategies and every run's rows. The app migrates its schema at start, so the
# moment the new image starts is the moment a rollback stops being a pure image
# swap. A dump before that moment is the only way back if a migration is wrong.
#
# The credentials are read INSIDE the container from its own environment
# ($POSTGRES_USER, $POSTGRES_DB), so this never reads the operator's .env.
#
# First deploy: no database container exists yet, so there is nothing to dump.
ssp_dump_database() {
    local label="$1" dest state
    [[ "${P[db_enabled]}" == true ]] || return 0
    state="$(ssp_inspect "${P[db_container]}" '{{.State.Status}}')" || state=missing
    if [[ "$state" == missing ]]; then
        info "no ${P[db_container]} yet — first deploy, nothing to dump"
        return 0
    fi
    [[ "$state" == running ]] || die "${P[db_container]} is $state; refusing to deploy without a dump"

    dest="${P[db_dump_dir]}/$(date -u +%Y%m%dT%H%M%SZ)-${label}.dump"
    ( umask 077
      "$(docker_bin)" exec "${P[db_container]}" \
          sh -c 'pg_dump --format=custom --username="$POSTGRES_USER" --dbname="$POSTGRES_DB"' \
          > "$dest" ) || { rm -f -- "$dest"; die "pg_dump failed; nothing was changed"; }
    [[ -s "$dest" ]] || { rm -f -- "$dest"; die "pg_dump produced an empty file; nothing was changed"; }
    ok "database dumped to $dest ($(du -h "$dest" | cut -f1))"
}

ssp_prune_dumps() {
    local keep="${P[db_keep]:-0}" count victim
    [[ "${P[db_enabled]}" == true ]] || return 0
    (( keep > 0 )) || return 0
    ssp_assert_safe_dir "${P[db_dump_dir]}"
    count="$(find "${P[db_dump_dir]}" -maxdepth 1 -type f -name '*.dump' | wc -l)"
    (( count > keep )) || return 0
    while IFS= read -r victim; do
        [[ -n "$victim" ]] || continue
        rm -f -- "${P[db_dump_dir]}/$victim" && info "pruned dump $victim"
    done < <(find "${P[db_dump_dir]}" -maxdepth 1 -type f -name '*.dump' -printf '%f\n' \
             | sort | head -n $(( count - keep )))
}

# ── health ──────────────────────────────────────────────────────────────────
ssp_health_gate() {
    local settle="${P[health_settle]:-20}" url
    case "${P[health_mode]}" in
        http)
            for url in ${P[health_http_urls]}; do
                ssp_health_http "$url" "$settle" || return 1
            done
            ssp_health_services ;;
        *)  ssp_health_container "$settle" ;;
    esac
}

# The HTTP gate sees two of the four containers. The worker answers nothing and
# the database only to the app, so a stopped one is found here.
ssp_health_services() {
    local name state failed=false
    while IFS=$'\t' read -r name state; do
        if [[ "$state" == running ]]; then
            ok "$name is running"
        else
            warn "$name is $state"
            failed=true
        fi
    done < <(compose ps --all --format '{{.Name}}{{"\t"}}{{.State}}')
    [[ "$failed" != true ]]
}

ssp_health_container() {
    local settle="$1" state waited=0 name restarts
    name="${P[app_container]}"

    info "letting the app settle for ${settle}s"
    while (( waited < settle )); do
        state="$(ssp_inspect "$name" '{{.State.Status}}')" || state=missing
        case "$state" in
            running|missing) : ;;
            *) warn "container $name is $state"; return 1 ;;
        esac
        sleep 1
        waited=$(( waited + 1 ))
    done

    state="$(ssp_inspect "$name" '{{.State.Status}}')" || state=missing
    [[ "$state" == running ]] || { warn "container $name is $state after ${settle}s"; return 1; }

    restarts="$(ssp_inspect "$name" '{{.RestartCount}}')" || restarts=0
    (( restarts == 0 )) || { warn "container restarted $restarts time(s) during settle"; return 1; }
    ok "container running, no restarts in ${settle}s"

    if [[ -n "${P[health_log_pattern]}" ]]; then
        if "$(docker_bin)" logs --tail 200 "$name" 2>&1 | grep -qF "${P[health_log_pattern]}"; then
            ok "log gate matched: ${P[health_log_pattern]}"
        else
            warn "log gate did NOT match: ${P[health_log_pattern]}"
            return 1
        fi
    fi
}

# A service with a missing setting stays up and says so in its /health. That passes
# the gate, because a rollback cannot fix a .env, but it is never silent.
ssp_health_http() {
    local url="$1" settle="$2" waited=0 body status
    require_cmds curl
    while (( waited < settle )); do
        if body="$(curl -fsS -m 3 "$url" 2>/dev/null)"; then
            ok "health endpoint responded: $url"
            info "$body"
            status="$(jq -r '.status // "unknown"' <<<"$body" 2>/dev/null || echo unknown)"
            [[ "$status" == ok ]] || warn "$url reports $status: its container's log names what .env lacks"
            return 0
        fi
        sleep 2
        waited=$(( waited + 2 ))
    done
    warn "health endpoint did not respond within ${settle}s: $url"
    return 1
}

# The public edge is a Cloudflare Tunnel run by systemd, outside this stack and
# shared with every other site on the box. This only reports on it. A tunnel
# that is down is never a reason to roll the app back, and restarting it from
# here would drop every other hostname it carries.
ssp_check_edge() {
    [[ -n "${P[edge_unit]}" ]] || return 0
    if systemctl is-active --quiet "${P[edge_unit]}" 2>/dev/null; then
        ok "${P[edge_unit]} is active"
    else
        warn "${P[edge_unit]} is not active; the app is up but unreachable from the internet"
    fi
    if [[ -n "${P[edge_origin]}" ]] && command -v curl >/dev/null; then
        if curl -fsS -m 3 -o /dev/null "${P[edge_origin]}" 2>/dev/null; then
            ok "tunnel origin answers on ${P[edge_origin]}"
        else
            warn "tunnel origin did not answer on ${P[edge_origin]} (app health already passed)"
        fi
    fi
}

ssp_capture_app_log() {
    local label="$1" dest
    dest="${P[app_log]}/$(date -u +%Y%m%dT%H%M%SZ)-$label.log"
    mkdir -p "${P[app_log]}" 2>/dev/null || return 0
    compose logs --no-color --tail 200 > "$dest" 2>&1 || true
    [[ -s "$dest" ]] && info "container log captured to $dest"
}

# ── retention ───────────────────────────────────────────────────────────────
# ssp_prune_rollbacks <dir> <keep>
#
# Only ever removes immediate subdirectories of a path already proven safe by
# ssp_assert_safe_dir. Sorted by modification time, so a dev label and a stable
# label compare by when they were archived rather than by spelling.
ssp_prune_rollbacks() {
    local dir="$1" keep="$2" count victim
    [[ -d "$dir" ]] || return 0
    ssp_assert_safe_dir "$dir"
    count="$(find "$dir" -mindepth 1 -maxdepth 1 -type d | wc -l)"
    (( count > keep )) || return 0
    while IFS= read -r victim; do
        [[ -n "$victim" ]] || continue
        rm -rf -- "${dir:?}/$victim" && info "pruned rollback $victim"
    done < <(find "$dir" -mindepth 1 -maxdepth 1 -type d -printf '%T@\t%f\n' \
             | sort -n | head -n $(( count - keep )) | cut -f2)
}

# ssp_prune_old_images <keep-version...> — remove this stack's own image tags
# that are neither running nor a rollback target. Scoped to the image prefix,
# so another stack's images on this shared box are never touched.
ssp_prune_old_images() {
    local tag version keepers=" $* "
    while IFS= read -r tag; do
        [[ -n "$tag" ]] || continue
        version="${tag##*:}"
        [[ "$keepers" == *" $version "* ]] && continue
        "$(docker_bin)" image rm "$tag" >/dev/null 2>&1 && info "removed image $tag"
    done < <("$(docker_bin)" image ls --format '{{.Repository}}:{{.Tag}}' \
             | grep -E "^${P[image_prefix]}-[a-z0-9_-]+:" || true)
}

ssp_rollback_versions() {
    find "${P[rollback_images]}" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' 2>/dev/null || true
}

ssp_summary() {
    local title="$1" pair; shift
    printf '\n%s══ %s ══%s\n' "$_c_bold" "$title" "$_c_rst"
    for pair in "$@"; do printf '     %-14s %s\n' "${pair%%=*}" "${pair#*=}"; done
    printf '\n'
    log "SUMMARY $title $*"
}

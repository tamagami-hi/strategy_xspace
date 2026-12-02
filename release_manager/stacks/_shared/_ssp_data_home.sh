#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_data_home.sh — the market data's own folders (DEP-11).
#
# Runs ON THE VPS. Sourced after _ssp_lib.sh by the deploy and the rollback, and
# by the test stack's ssp_test.sh, which rehearses the same move on folders of
# its own. It reads P[data_app], P[data_uid], P[data_market], P[data_registry]
# and P[data_lots], and calls die, warn, ok, info and docker_bin.
#
# market/, registry/ and lots/ live on the market-data drive, each mounted where
# the app has always read it, /app/data/<name>, so no path inside a container
# changes. Their parent belongs to the login user and the folders to uid 10001,
# and no sudo is used: a one-off ssp-* container runs as uid 10001 with the
# parent's group added, which is what lets it make a folder there.
#
# The first deploy that mounts them moves what the app data holds under each
# name, with the app stopped. A folder that is already there is never copied
# over, so a second deploy changes nothing, and a release rolled back to and
# then deployed again never has older data copied over newer. The old copies
# stay where they were: the release before this one mounts only the app data,
# so a rollback to it starts on them, as they stood at the move. A later
# release removes them.
# ─────────────────────────────────────────────────────────────────────────────

SSP_DATA_HOME_NAMES=(market registry lots)

# SSP_DATA_HOME_MOVE — run as uid 10001 with $1 the app data (it may not exist),
# $2 the parent, $3 the folder's name in the app data, $4 its name in the parent.
# It prints one line: present, made, or moved <files> <bytes>. The copy is made
# beside the root and renamed into place only once every entry's path, type and
# size equals the original's, so a root that exists is a whole copy; a copy an
# earlier run left torn is begun again.
SSP_DATA_HOME_MOVE='set -eu
old="$1/$3"; to="$2/$4"; staging="$2/.$4.moving"
listing() { (cd "$1" && find . \( -type f -printf "f %s %P\n" \) -o -printf "%y - %P\n" | LC_ALL=C sort | sha256sum); }
[ ! -e "$to" ] || { echo present; exit 0; }
trap "rm -rf \"\$staging\"" EXIT
rm -rf "$staging"
[ -d "$old" ] || { mkdir -m 750 "$to"; echo made; exit 0; }
mkdir -m 750 "$staging"
cp -a "$old/." "$staging/"
[ "$(listing "$old")" = "$(listing "$staging")" ] || { echo "the copy of $3 differs from it" >&2; exit 4; }
files=$(find "$staging" -type f | wc -l)
bytes=$(find "$staging" -type f -printf "%s\n" | awk "{ s += \$1 } END { print s + 0 }")
mv "$staging" "$to"
echo "moved $files $bytes"'

# ssp_data_home_roots — one "name<TAB>root" line per folder.
ssp_data_home_roots() {
    local name
    for name in "${SSP_DATA_HOME_NAMES[@]}"; do
        printf '%s\t%s\n' "$name" "${P[data_$name]}"
    done
}

# ssp_mounts_data_home <compose file> — whether that release mounts the folders.
# The releases before DEP-11 mount the app data alone, and none is asked of them.
ssp_mounts_data_home() { [[ -f "$1" ]] && grep -q 'SSP_MARKET_ROOT' "$1"; }

# ssp_assert_data_home_parents — before a deploy changes anything. The parent is
# the operator's, so it is never made here.
ssp_assert_data_home_parents() {
    local name root parent
    while IFS=$'\t' read -r name root; do
        parent="$(dirname "$root")"
        [[ -d "$parent" ]] \
            || die "the parent of the $name folder is missing — as the login user, run: mkdir -p $parent"
    done < <(ssp_data_home_roots)
    ok "the market data folders' parents are present"
}

# ssp_data_home_problem — the first folder that is missing or not uid 10001's,
# said on stderr; status 1 when there is one.
ssp_data_home_problem() {
    local name root owner
    while IFS=$'\t' read -r name root; do
        if [[ ! -d "$root" ]]; then
            printf 'the %s folder %s is missing: a deploy makes it\n' "$name" "$root" >&2
            return 1
        fi
        owner="$(stat -c '%u' "$root" 2>/dev/null || echo '?')"
        if [[ "$owner" != "${P[data_uid]}" ]]; then
            printf 'the %s folder %s belongs to uid %s, the containers run as %s\n' \
                "$name" "$root" "$owner" "${P[data_uid]}" >&2
            return 1
        fi
    done < <(ssp_data_home_roots)
}

ssp_assert_data_home() {
    local problem
    problem="$(ssp_data_home_problem 2>&1)" || die "$problem"
    ok "market, registry and lots folders owned by uid ${P[data_uid]}"
}

# ssp_assert_data_home_for <compose file> — a reload or a rollback starts what
# the file names, and docker would make a missing folder as root.
ssp_assert_data_home_for() {
    ssp_mounts_data_home "$1" || return 0
    ssp_assert_data_home
}

# ssp_data_home_move_one <image> <container> <name> <root> — the app data is
# mounted read-only and only when it exists, with --mount, so docker never makes
# either side.
ssp_data_home_move_one() {
    local image="$1" container="$2" name="$3" root="$4" parent group out files bytes
    local old=()
    parent="$(dirname "$root")"
    group="$(stat -c '%g' "$parent")" || return 1
    [[ ! -d "${P[data_app]}" ]] || old=(--mount "type=bind,src=${P[data_app]},dst=/old,readonly")
    out="$("$(docker_bin)" run --rm --pull never --name "$container" --network none \
        --user "${P[data_uid]}:${P[data_uid]}" --group-add "$group" --read-only --cap-drop ALL \
        --security-opt no-new-privileges:true --tmpfs /tmp:size=16m --entrypoint sh \
        "${old[@]}" --mount "type=bind,src=$parent,dst=/parent" \
        "$image" -c "$SSP_DATA_HOME_MOVE" sh /old /parent "$name" "$(basename "$root")")" || {
        warn "the $name folder was not made or moved: ${out:-the container failed}"
        return 1
    }
    case "$out" in
        present) info "$root is already there; nothing copied" ;;
        made)    ok "made $root for uid ${P[data_uid]}" ;;
        moved\ *)
            read -r _ files bytes <<<"$out"
            ok "moved ${P[data_app]}/$name to $root: $files files, $bytes bytes, every entry checked"
            info "the old copy stays in ${P[data_app]}/$name for a rollback" ;;
        *) warn "the $name folder: the container said $out"; return 1 ;;
    esac
}

# ssp_prepare_data_home <image> <container prefix> <stop function> — makes each
# missing folder, or moves it from the app data, after calling the stop function
# once, so the app, the worker and the feed hold nothing open. Status 1 on any
# failure, with nothing removed, so the caller can start the release before.
ssp_prepare_data_home() {
    local image="$1" prefix="$2" stop="$3" name root missing=()
    while IFS=$'\t' read -r name root; do
        [[ -e "$root" ]] || missing+=("$name")
    done < <(ssp_data_home_roots)
    if (( ${#missing[@]} > 0 )); then
        "$stop" || return 1
        for name in "${missing[@]}"; do
            ssp_data_home_move_one "$image" "$prefix-$name" "$name" "${P[data_$name]}" || return 1
        done
    fi
    local problem
    problem="$(ssp_data_home_problem 2>&1)" || { warn "$problem"; return 1; }
    ok "market, registry and lots folders owned by uid ${P[data_uid]}"
}

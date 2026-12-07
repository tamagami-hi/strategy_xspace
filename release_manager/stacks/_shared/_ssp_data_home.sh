#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_data_home.sh — the market data's own folders (DEP-12).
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
# name, with the app stopped. Two marks keep that move honest afterwards:
#
#   .ssp-whole in each folder a deploy made or moved, written before the folder
#   is renamed into place. A folder without it (made by hand, say) is not taken
#   as whole: nothing moves into it, and the deploy stops and says why.
#
#   .ssp-moved in each old copy, written as it is moved. The old copies stay in
#   the app data, because the release before this one mounts only that, so a
#   rollback to it starts on them and writes there. A deploy that finds a file
#   in an old copy newer than its mark stops before it changes anything and
#   names the files, for the operator to keep them or let them go.
#
# A folder that is whole, with nothing newer in its old copy, is never touched,
# so a second deploy changes nothing. Once no rollback release a deploy keeps is
# older than D59, the deploy empties the old copies of market/ and registry/
# (DEP-13, below).
# ─────────────────────────────────────────────────────────────────────────────

SSP_DATA_HOME_NAMES=(market registry lots)

# SSP_DATA_HOME_MOVE — run as uid 10001 with $1 the app data (it may not exist),
# $2 the parent, $3 the folder's name in the app data, $4 its name in the parent.
# It prints one line: present, made, or moved <files> <bytes>. The old copy is
# marked first, while the app is stopped, so anything written to it later is
# newer than the mark. The copy, the mark left out, is made beside the root,
# compared entry by entry with the original, marked whole and only then renamed
# into place; a copy an earlier run left torn is begun again.
SSP_DATA_HOME_MOVE='set -eu
old="$1/$3"; to="$2/$4"; staging="$2/.$4.moving"
listing() { (cd "$1" && find . -name .ssp-moved -prune -o \( -type f -printf "f %s %P\n" \) -o -printf "%y - %P\n" | LC_ALL=C sort | sha256sum); }
now() { date -u +%Y-%m-%dT%H:%M:%SZ; }
whole() { printf "%s at %s\n" "$2" "$(now)" > "$1/.ssp-whole"; }
[ ! -e "$to" ] || { echo present; exit 0; }
trap "rm -rf \"\$staging\"" EXIT
rm -rf "$staging"
mkdir -m 750 "$staging"
if [ ! -d "$old" ]; then whole "$staging" "made empty"; mv "$staging" "$to"; echo made; exit 0; fi
printf "moved to the market data drive at %s\n" "$(now)" > "$old/.ssp-moved"
cp -a "$old/." "$staging/"
rm -f "$staging/.ssp-moved"
[ "$(listing "$old")" = "$(listing "$staging")" ] || { echo "the copy of $3 differs from it" >&2; exit 4; }
files=$(find "$staging" -type f | wc -l)
bytes=$(find "$staging" -type f -printf "%s\n" | awk "{ s += \$1 } END { print s + 0 }")
whole "$staging" "moved $files files, $bytes bytes"
mv "$staging" "$to"
echo "moved $files $bytes"'

# SSP_DATA_HOME_CHECK — run as uid 10001 with the same arguments, everything
# read-only. It prints missing, unmarked, whole, or newer and then each file of
# the old copy written after its mark (any file, when the move never marked it,
# since the move found nothing there), relative to the old copy.
SSP_DATA_HOME_CHECK='set -eu
old="$1/$3"; to="$2/$4"
[ -e "$to" ] || { echo missing; exit 0; }
[ -f "$to/.ssp-whole" ] || { echo unmarked; exit 0; }
[ -d "$old" ] || { echo whole; exit 0; }
if [ -f "$old/.ssp-moved" ]; then
    newer=$(cd "$old" && find . -type f -newer .ssp-moved ! -name .ssp-moved -printf "%P\n" | LC_ALL=C sort)
else
    newer=$(cd "$old" && find . -type f -printf "%P\n" | LC_ALL=C sort)
fi
[ -n "$newer" ] || { echo whole; exit 0; }
echo newer
printf "%s\n" "$newer"'

# ssp_data_home_roots — one "name<TAB>root" line per folder.
ssp_data_home_roots() {
    local name
    for name in "${SSP_DATA_HOME_NAMES[@]}"; do
        printf '%s\t%s\n' "$name" "${P[data_$name]}"
    done
}

# ssp_mounts_data_home <compose file> — whether that release mounts the folders.
# The releases before DEP-12 mount the app data alone, and none is asked of them.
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

# ssp_data_home_run <image> <container> <ro|rw|old> <name> <root> <script>
# [argument...] — the script in a one-off container as uid 10001 with the
# parent's group added, the arguments after the folder's two names. The app data
# is mounted only when it exists and with --mount, so docker never makes either
# side. Both are read-only for a check (ro); a move writes the old copy's mark and
# the new folder (rw); a removal writes the app data alone (old).
ssp_data_home_run() {
    local image="$1" container="$2" access="$3" name="$4" root="$5" script="$6"
    local parent group old=() parent_mount
    shift 6
    parent="$(dirname "$root")"
    group="$(stat -c '%g' "$parent")" || return 1
    parent_mount="type=bind,src=$parent,dst=/parent"
    [[ ! -d "${P[data_app]}" ]] || old=(--mount "type=bind,src=${P[data_app]},dst=/old")
    [[ "$access" == rw ]] || parent_mount+=",readonly"
    [[ "$access" != ro || ${#old[@]} -eq 0 ]] || old[1]+=",readonly"
    "$(docker_bin)" run --rm --pull never --name "$container" --network none \
        --user "${P[data_uid]}:${P[data_uid]}" --group-add "$group" --read-only --cap-drop ALL \
        --security-opt no-new-privileges:true --tmpfs /tmp:size=16m --entrypoint sh \
        "${old[@]}" --mount "$parent_mount" \
        "$image" -c "$script" sh /old /parent "$name" "$(basename "$root")" "$@" < /dev/null
}

ssp_data_home_move_one() {
    local image="$1" container="$2" name="$3" root="$4" out files bytes
    out="$(ssp_data_home_run "$image" "$container" rw "$name" "$root" "$SSP_DATA_HOME_MOVE")" || {
        warn "the $name folder was not made or moved: ${out:-the container failed}"
        return 1
    }
    case "$out" in
        present) info "$root is already there; nothing copied" ;;
        made)    ok "made $root for uid ${P[data_uid]}" ;;
        moved\ *)
            read -r _ files bytes <<<"$out"
            ok "moved ${P[data_app]}/$name to $root: $files files, $bytes bytes, every entry checked"
            info "the old copy stays in ${P[data_app]}/$name for a rollback, marked as moved" ;;
        *) warn "the $name folder: the container said $out"; return 1 ;;
    esac
}

ssp_data_home_unmarked() {
    local name="$1" root="$2"
    warn "the $name folder $root is there without the mark a deploy leaves in a folder it made whole (.ssp-whole): it was made by hand or by a copy that did not finish, and may be empty or partial. Nothing moves into a folder that is there."
    warn "to have it made again from ${P[data_app]}/$name, set it aside as $(id -un) and deploy again: mv -T $root $root.aside-$(date +%Y%m%dT%H%M%S)"
}

# ssp_data_home_newer <image> <container> <name> <root> <files> — the files a
# release wrote to an old copy after its move, which the folder on the drive
# lacks, and the operator's two ways on.
ssp_data_home_newer() {
    local image="$1" container="$2" name="$3" root="$4" files="$5" count
    count="$(wc -l <<<"$files")"
    warn "the old copy ${P[data_app]}/$name holds $count file(s) written after it was moved to $root, by a release that ran on the app data since (a rollback, or a deploy that failed part-way); $root lacks them:"
    head -n 20 <<<"$files" | sed "s#^#       ${P[data_app]}/$name/#" >&2
    (( count <= 20 )) || warn "and $(( count - 20 )) more"
    warn "to keep them, set $root aside as $(id -un) and deploy again, which moves the old copy anew: mv -T $root $root.aside-$(date +%Y%m%dT%H%M%S)"
    warn "to let them go (registry_check makes the ids and market rows again from the archive), mark the old copy again and deploy again: $(docker_bin) run --rm --pull never --name $container --network none --user ${P[data_uid]}:${P[data_uid]} --read-only --cap-drop ALL --security-opt no-new-privileges:true --entrypoint touch --mount type=bind,src=${P[data_app]},dst=/old $image /old/$name/.ssp-moved"
}

# ssp_prepare_data_home <image> <container prefix> <stop function> — asks each
# folder what it is first, everything read-only. A folder there but not marked
# whole, or an old copy written after its move, is said and the status is 2,
# with nothing stopped or changed. Otherwise each missing folder is made, or
# moved from the app data, after calling the stop function once, so the app, the
# worker and the feed hold nothing open; status 1 on a failure there, with
# nothing removed, so the caller can start the release before.
ssp_prepare_data_home() {
    local image="$1" prefix="$2" stop="$3" name root out missing=() stops=false
    while IFS=$'\t' read -r name root; do
        out="$(ssp_data_home_run "$image" "$prefix-check-$name" ro "$name" "$root" "$SSP_DATA_HOME_CHECK")" || {
            warn "the $name folder could not be checked: ${out:-the container failed}"
            return 1
        }
        case "${out%%$'\n'*}" in
            missing)  missing+=("$name") ;;
            whole)    ;;
            unmarked) ssp_data_home_unmarked "$name" "$root"; stops=true ;;
            newer)    ssp_data_home_newer "$image" "$prefix-mark-$name" "$name" "$root" "$(sed 1d <<<"$out")"
                      stops=true ;;
            *) warn "the $name folder: the check said $out"; return 1 ;;
        esac
    done < <(ssp_data_home_roots)
    [[ "$stops" == false ]] || return 2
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

# ── the old copies go (DEP-13) ──────────────────────────────────────────────
#
# Every release from D59 (0.1.1-dev.1187) on mounts the drive's folders over the
# old copies, so once no rollback release a deploy keeps is older than that,
# nothing reads them. The deploy then empties each old copy of market/ and
# registry/ through the stack's own image as uid 10001, and only one that carries
# the move's mark, whose folder on the drive is marked whole, with nothing in it
# newer than the mark. The folder itself stays: it is where the running release
# mounts the drive's folder, and a mount point removed under running containers
# takes their mount with it. lots/ is not one DEP-13 names, and stays (Q-92).

SSP_OLD_COPY_NAMES=(market registry)
SSP_OLD_COPIES_FROM=0.1.1-dev.1187

# SSP_OLD_COPY_CLEAR — run as uid 10001 with the move's four arguments and $5
# report or remove. It prints absent, empty, unmarked, unwhole, newer and then
# each file written after the mark, would <files> <bytes>, or removed <files>
# <bytes>. The mark goes last, so a removal cut short leaves nothing newer.
SSP_OLD_COPY_CLEAR='set -eu
old="$1/$3"; to="$2/$4"
[ -d "$old" ] || { echo absent; exit 0; }
[ -n "$(find "$old" -mindepth 1 -print -quit)" ] || { echo empty; exit 0; }
[ -f "$old/.ssp-moved" ] || { echo unmarked; exit 0; }
[ -f "$to/.ssp-whole" ] || { echo unwhole; exit 0; }
newer=$(cd "$old" && find . -type f -newer .ssp-moved ! -name .ssp-moved -printf "%P\n" | LC_ALL=C sort)
[ -z "$newer" ] || { echo newer; printf "%s\n" "$newer"; exit 0; }
files=$(find "$old" -type f ! -path "$old/.ssp-moved" | wc -l)
bytes=$(find "$old" -type f ! -path "$old/.ssp-moved" -printf "%s\n" | awk "{ s += \$1 } END { print s + 0 }")
[ "$5" = remove ] || { echo "would $files $bytes"; exit 0; }
find "$old" -mindepth 1 -maxdepth 1 ! -name .ssp-moved -exec rm -rf {} +
rm -f "$old/.ssp-moved"
echo "removed $files $bytes"'

# ssp_release_key <label> — "major minor patch released dev" for X.Y.Z (released
# 1) or X.Y.Z-dev.N[.gSHA][.dirty], the dev label before X.Y.Z (released 0, dev
# N); status 1 for any other name.
ssp_release_key() {
    local pattern='^([0-9]+)\.([0-9]+)\.([0-9]+)(-dev\.([0-9]+)(\.g[0-9a-f]+)?(\.dirty)?)?$'
    [[ "$1" =~ $pattern ]] || return 1
    local released=1 dev=0
    [[ -z "${BASH_REMATCH[4]}" ]] || { released=0; dev="${BASH_REMATCH[5]}"; }
    printf '%d %d %d %d %d\n' "$((10#${BASH_REMATCH[1]}))" "$((10#${BASH_REMATCH[2]}))" \
        "$((10#${BASH_REMATCH[3]}))" "$released" "$((10#$dev))"
}

# ssp_release_from_d59 <label> — whether the release is D59 or later; a name
# that is no release label is taken as older, so it keeps the old copies.
ssp_release_from_d59() {
    local found wanted label=() first=() i
    found="$(ssp_release_key "$1")" || return 1
    wanted="$(ssp_release_key "$SSP_OLD_COPIES_FROM")" || return 1
    read -r -a label <<<"$found"
    read -r -a first <<<"$wanted"
    for i in 0 1 2 3 4; do
        if (( label[i] != first[i] )); then
            (( label[i] > first[i] )) && return 0
            return 1
        fi
    done
    return 0
}

# ssp_remove_old_copy <image> <container> <report|remove> <name> — one old copy,
# said as it goes; status 1 when the container failed.
ssp_remove_old_copy() {
    local image="$1" container="$2" mode="$3" name="$4" access=ro out files bytes
    local root="${P[data_$4]}" copy="${P[data_app]}/$4"
    [[ "$mode" != remove ]] || access=old
    out="$(ssp_data_home_run "$image" "$container" "$access" "$name" "$root" "$SSP_OLD_COPY_CLEAR" "$mode" 2>&1)" || {
        warn "the old copy $copy was not removed: ${out:-the container failed}"
        return 1
    }
    case "${out%%$'\n'*}" in
        absent|empty) info "$copy holds no old copy: nothing to remove" ;;
        unmarked) info "$copy is left: it lacks the move's mark (.ssp-moved), so no deploy moved it" ;;
        unwhole) warn "$copy is left: $root is not marked whole (.ssp-whole), so the old copy may be the only one" ;;
        newer)
            warn "$copy is left: it holds file(s) written after its move, which $root lacks:"
            sed 1d <<<"$out" | head -n 20 | sed "s#^#       $copy/#" >&2 ;;
        would\ *)
            read -r _ files bytes <<<"$out"
            info "would remove $copy: $files files, $bytes bytes, keeping the folder as the mount point" ;;
        removed\ *)
            read -r _ files bytes <<<"$out"
            ok "removed $copy: $files files, $bytes bytes; the folder stays as the running release's mount point" ;;
        *) warn "the old copy $copy: the container said $out"; return 1 ;;
    esac
}

# ssp_remove_old_copies <image> <container prefix> <report|remove> [kept...] —
# with every kept rollback release D59 or later, each old copy is emptied, or
# what would go is reported; otherwise both stay, and each release that keeps
# them is named. Status 1 when a container failed.
ssp_remove_old_copies() {
    local image="$1" prefix="$2" mode="$3" version name held=() failed=0
    shift 3
    for version in "$@"; do
        ssp_release_from_d59 "$version" || held+=("$version")
    done
    if (( ${#held[@]} > 0 )); then
        for version in "${held[@]}"; do
            info "$version is kept for a rollback and is older than D59 ($SSP_OLD_COPIES_FROM), so it reads the old copies"
        done
        info "${P[data_app]}/market and ${P[data_app]}/registry stay until a deploy keeps only D59 or later"
        return 0
    fi
    for name in "${SSP_OLD_COPY_NAMES[@]}"; do
        ssp_remove_old_copy "$image" "$prefix-$name" "$mode" "$name" || failed=1
    done
    return "$failed"
}

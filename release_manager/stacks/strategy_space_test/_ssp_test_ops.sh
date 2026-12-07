#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_test_ops.sh — the test stack's server side for every command but up
# (DEP-10).
#
# Runs ON THE VPS. Sourced by ssp_test.sh --on-server after _ssp_test_up.sh,
# whose compose, psql_test, gate, stop_app and initialised it uses. It holds
# old-copies, seed-move, down, status, admin-password, drive and the image
# loading behind load.
# ─────────────────────────────────────────────────────────────────────────────

# The rehearsal's old copies in $MOVE_FROM, which up's move marked, asked of with
# the deploy's own code (DEP-13) through the running test image: reported, or
# removed with --remove. No release the test can start reads them, since its
# compose file mounts $DATA_HOME's folders, so no kept release holds them back.
server_old_copies() {
    local mode=report
    case "${1:-}" in
        '') ;;
        --remove) mode=remove ;;
        *) die "usage: old-copies [--remove]" ;;
    esac
    [[ "$SSP_VERSION" != none ]] || die "the test stack has not been started: run up first"
    ssp_remove_old_copies "ssp-app:$SSP_VERSION" ssp-test-old-copy "$mode"
}

# The rehearsal's stand-in for the live app data folder: uid 10001's, mode 750,
# with a copy of the test volume's market/ and registry/, made once with the
# test app and worker stopped. The next up moves them into $DATA_HOME.
server_seed_move() {
    local version="${1:?usage: seed-move VERSION}" parent
    parent="$(dirname "$MOVE_FROM")"
    [[ ! -e "$MOVE_FROM" ]] || die "$MOVE_FROM is there already"
    docker image inspect "ssp-app:$version" >/dev/null 2>&1 || die "ssp-app:$version is not on the box"
    install -d -m 770 "$parent"
    stop_app
    docker run --rm --pull never --name ssp-test-seed-move --network none \
        --user "$SSP_UID:$SSP_UID" --group-add "$(stat -c %g "$parent")" --read-only \
        --cap-drop ALL --security-opt no-new-privileges:true --entrypoint sh \
        --mount type=volume,src=ssp_test_data,dst=/volume,readonly \
        --mount "type=bind,src=$parent,dst=/parent" "ssp-app:$version" -c '
            set -eu
            mkdir -m 750 "/parent/$1"
            cp -a /volume/market /volume/registry "/parent/$1/"
            cd "/parent/$1"
            echo "$(find . -type f | wc -l) files, $(du -sb --apparent-size . | cut -f1) bytes in market/ and registry/"
        ' sh "$(basename "$MOVE_FROM")" | sed "s#^#   $MOVE_FROM: #"
}

server_down() {
    local volumes=()
    case "${1:-}" in
        '') ;;
        --volumes) volumes=(--volumes) ;;
        *) die "usage: down [--volumes]" ;;
    esac
    gate
    docker rm -f "$INIT_CONTAINER" >/dev/null 2>&1 || true
    compose down "${volumes[@]}"
}

server_status() {
    docker ps -a --filter "label=com.docker.compose.project=$PROJECT" \
        --format 'table {{.Names}}\t{{.Image}}\t{{.Status}}'
    say "version: $SSP_VERSION"
    say "health: $(curl -fsS --max-time 5 "$HEALTH_URL" 2>/dev/null || printf 'no answer')"
    docker system df -v | awk '$1 ~ /^ssp_test_/ { print "   volume " $1 ": " $NF }'
    local key
    for key in "${LIMIT_KEYS[@]}"; do
        say "$key: $(sed -n "s/^${key}=//p" "$ENV_FILE" 2>/dev/null | grep . || printf 'unset, the worker default')"
    done
    [[ "$(docker inspect -f '{{.State.Running}}' ssp-test-postgres 2>/dev/null)" == true ]] || return 0
    initialised || { say "not initialised"; return 0; }
    say "hold: $(psql_test <<<"select value from public.settings where key = 'market_hours_hold'")"
    psql_test <<'SQL' | sed 's/^/   registry_check: /'
select status, to_char(created_at at time zone 'Asia/Kolkata', 'YYYY-MM-DD HH24:MI'),
       coalesce(to_char(started_at at time zone 'Asia/Kolkata', 'HH24:MI'), '-'),
       coalesce(to_char(finished_at at time zone 'Asia/Kolkata', 'HH24:MI'), '-')
from public.jobs where kind = 'registry_check' order by created_at desc limit 3
SQL
}

server_admin_password() {
    [[ "$(docker inspect -f '{{.State.Running}}' ssp-test-app 2>/dev/null)" == true ]] \
        || die "ssp-test-app is not running"
    ( umask 077; openssl rand -hex 24 > "$PASSWORD_FILE.new" )
    local errors="$ROOT/env/reset.err"
    if cat "$PASSWORD_FILE.new" "$PASSWORD_FILE.new" \
        | docker exec -i ssp-test-app ssp-app admin reset-password 2>"$errors"; then
        mv -- "$PASSWORD_FILE.new" "$PASSWORD_FILE"
        rm -f -- "$errors"
        say "kept in $PASSWORD_FILE (mode 600)"
    else
        rm -f -- "$PASSWORD_FILE.new"
        local reason
        reason="$(tail -n 1 "$errors" 2>/dev/null)"
        rm -f -- "$errors"
        die "the test admin's password was not reset: $reason"
    fi
}

# The driver and its files arrive as a tar on stdin and are unpacked into a
# folder of this drive's own in the worker's tmpfs, so two drives never meet;
# the password goes in on stdin, so the worker never needs a path to the env
# folder and the password is never an argument.
server_drive() {
    local user dir status=0
    [[ -f "$PASSWORD_FILE" ]] || die "no test admin password yet: run admin-password first"
    user="$(sed -n 's/^SSP_ADMIN_USERNAME=//p' "$ENV_FILE")"
    dir="$(docker exec ssp-test-worker mktemp -d /tmp/ssp-test-drive.XXXXXX)"
    docker exec -i ssp-test-worker tar -x -C "$dir" || status=$?
    if [[ "$status" == 0 ]]; then
        docker exec -i -w "$dir" ssp-test-worker python3 -I driver.py \
            --username "$user" --password-file /dev/stdin "$@" < "$PASSWORD_FILE" || status=$?
    fi
    docker exec ssp-test-worker rm -rf "$dir"
    return "$status"
}

server_image_state() {
    local id
    id="$(docker image inspect -f '{{.Id}}' "$1" 2>/dev/null)" || { printf 'absent\n'; return 0; }
    if [[ "$id" == "$2" ]]; then printf 'same\n'; else printf 'other\n'; fi
}

# Every tag docker load would apply: the save's manifest, its OCI index and its
# legacy repositories file.
image_tags() {
    local file="$1"
    {
        tar -xzOf "$file" manifest.json | jq -r '.[].RepoTags[]?'
        tar -xzOf "$file" index.json \
            | jq -r '.manifests[].annotations["io.containerd.image.name"] // empty | sub("^docker.io/library/"; "")'
        tar -xzOf "$file" repositories 2>/dev/null \
            | jq -r 'to_entries[] | .key as $repo | .value | keys[] | "\($repo):\(.)"' || true
    } | sort -u
}

server_load_image() {
    local tag="$1" file="$ROOT/images/$2" sha="$3" digest="$4" refs
    [[ "$tag" =~ ^ssp-(app|worker):[0-9A-Za-z][0-9A-Za-z._-]*$ ]] || die "$tag is not an ssp-app or ssp-worker tag"
    [[ "$(sha256sum "$file" | cut -d' ' -f1)" == "$sha" ]] || die "$file arrived damaged"
    [[ "$(image_tags "$file")" == "$tag" ]] || die "$file carries a tag other than $tag: refusing"
    refs="$(tar -xzOf "$file" index.json \
        | jq -r '.manifests[].annotations["org.opencontainers.image.ref.name"] // empty' | sort -u)"
    [[ -z "$refs" || "$refs" == "$tag" || "$refs" == "${tag#*:}" ]] \
        || die "$file names another reference ($refs): refusing"
    [[ "$(server_image_state "$tag" "$digest")" == absent ]] || die "$tag appeared meanwhile: refusing"
    docker load -i "$file"
    [[ "$(server_image_state "$tag" "$digest")" == same ]] || die "$tag did not load as $digest"
}

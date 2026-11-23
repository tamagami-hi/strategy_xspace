#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# ops_export.sh — BUILD stage. Runs ONLY on this computer, never on the VPS.
#
# Run from status.sh (Export menu, or --do export). Responsibilities:
#   1. Determine the version label — the only place that does.
#   2. Build each image from the working tree, one at a time, and prove it
#      starts. CARGO_BUILD_JOBS in the environment caps the Rust builds.
#   3. docker save | gzip them into a versioned bundle under build/<host>/.
#   4. Copy the VPS-native scripts, compose file, paths.json and .env.example
#      into the bundle, so it is everything the VPS needs.
#   5. Write manifest.json and checksums.sha256.
#
# Explicitly NOT this module's job: touching the VPS, running compose anywhere,
# or any git write.
# ─────────────────────────────────────────────────────────────────────────────

# op_export <paths.json> <stack> [--skip-build] [--keep N]
op_export() {
    local paths_file="$1" stack="$2"; shift 2
    local skip_build=false keep=3
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --skip-build) skip_build=true; shift ;;
            --keep)
                [[ "${2:-}" =~ ^[0-9]+$ && "$2" -ge 1 ]] || { err "--keep needs a positive integer"; exit 1; }
                keep="$2"; shift 2 ;;
            *) err "unknown export option: $1"; exit 1 ;;
        esac
    done

    local c
    for c in docker jq gzip sha256sum git; do
        command -v "$c" >/dev/null || { err "$c is required"; exit 1; }
    done

    # ── version label ───────────────────────────────────────────────────────
    local canonical version kind
    [[ -f "$ROOT_DIR/Cargo.toml" ]] || { err "no Cargo.toml at the repository root"; exit 1; }
    canonical="$(cargo_version "$ROOT_DIR/Cargo.toml")" || exit 1
    assert_semver "$canonical" || exit 1
    # A release tag on HEAD must name Cargo.toml's version, or the bundle
    # would carry one version and the tag another.
    local tagged
    for tagged in $(head_release_tags "$ROOT_DIR"); do
        [[ "$tagged" == "$canonical" ]] \
            || { err "HEAD is tagged v$tagged but Cargo.toml says $canonical; fix one with release"; exit 1; }
    done
    if on_exact_release_tag "$ROOT_DIR" "$canonical"; then
        version="$canonical"; kind=stable
    else
        version="$(dev_version "$(bump_version "$canonical" patch)" "$ROOT_DIR")"; kind=dev
    fi

    local stamp build_name bundle git_sha git_branch git_dirty=false
    stamp="$(date -u +%Y%m%dT%H%M%SZ)"
    build_name="$(host_build_dir "$stack")" || exit 1
    bundle="$BUILD_DIR/$build_name/${version}-${stamp}"
    git_sha="$(git -C "$ROOT_DIR" rev-parse HEAD 2>/dev/null || echo unknown)"
    git_branch="$(git -C "$ROOT_DIR" symbolic-ref --short -q HEAD 2>/dev/null || echo detached)"
    git_dirty "$ROOT_DIR" && git_dirty=true

    banner "EXPORT · $stack"
    field "environment" "$(stack_attr "$stack" env)"
    field "version"     "$version"
    field "kind"        "$kind"
    field "commit"      "${git_sha:0:9}$([[ "$git_dirty" == true ]] && printf ' (dirty)')"
    field "bundle"      "${bundle#"$ROOT_DIR"/}"

    mkdir -p "$bundle/images"
    # A bundle is only meaningful once manifest.json exists. If this aborts
    # before that, the partial directory goes, so the newest-bundle selection
    # can never pick up a half-built release.
    EXPORT_BUNDLE="$bundle"; EXPORT_COMPLETE=false
    trap 'if [[ "$EXPORT_COMPLETE" != true && -d "$EXPORT_BUNDLE" ]]; then rm -rf -- "$EXPORT_BUNDLE"; printf "   removed incomplete bundle\n" >&2; fi' EXIT

    # ── build ───────────────────────────────────────────────────────────────
    local tag key archive uid
    uid="$(paths_get "$paths_file" .data.uid)" || exit 1
    [[ "$skip_build" == true ]] || export_assert_build_inputs "$stack" "$paths_file"
    while IFS=: read -r key archive; do
        [[ -n "$key" ]] || continue
        tag="$(stack_image_tag "$stack" "$key" "$version")"
        if [[ "$skip_build" == true ]]; then
            section "BUILD IMAGE" "$tag skipped by --skip-build"
            docker image inspect "$tag" >/dev/null 2>&1 \
                || { err "image not present: $tag (build it first)"; exit 1; }
        else
            section "BUILD IMAGE" "$tag"
            export_build_image "$key" "$tag"
        fi
        export_accept_image "$stack" "$key" "$tag" "$uid"
    done < <(stack_images "$stack")

    # ── save ────────────────────────────────────────────────────────────────
    section "SAVE IMAGES"
    local images_json='{}' sha
    while IFS=: read -r key archive; do
        [[ -n "$key" ]] || continue
        tag="$(stack_image_tag "$stack" "$key" "$version")"
        step "saving $tag"
        # gzip -n omits the timestamp so identical input yields an identical
        # archive, and the checksum means something across rebuilds.
        docker save "$tag" | gzip -n > "$bundle/images/$archive"
        sha="$(sha256sum "$bundle/images/$archive" | cut -d' ' -f1)"
        images_json="$(jq --arg k "$key" --arg tag "$tag" --arg a "images/$archive" --arg s "$sha" \
            '.[$k] = {tag: $tag, archive: $a, sha256: $s}' <<<"$images_json")"
        ok "$archive  $(du -h "$bundle/images/$archive" | cut -f1)"
    done < <(stack_images "$stack")

    # ── stage ───────────────────────────────────────────────────────────────
    section "STAGE VPS ARTIFACTS"
    export_stage_files "$stack" "$paths_file" "$bundle"

    # ── manifest ────────────────────────────────────────────────────────────
    section "MANIFEST"
    local compose_name
    compose_name="$(stack_attr "$stack" compose)"
    jq -n \
        --arg version "$version" --arg kind "$kind" --arg stack "$stack" \
        --arg host "$SSP_HOST" --arg environment "$(stack_attr "$stack" env)" \
        --arg created_at "$stamp" --arg git_sha "$git_sha" --arg git_branch "$git_branch" \
        --argjson git_dirty "$git_dirty" \
        --arg compose_file "$compose_name" \
        --arg compose_sha "$(sha256sum "$bundle/$compose_name" | cut -d' ' -f1)" \
        --arg paths_sha "$(sha256sum "$bundle/paths.json" | cut -d' ' -f1)" \
        --argjson images "$images_json" \
        '{version: $version, kind: $kind, stack: $stack, host: $host,
          environment: $environment, created_at: $created_at,
          git_sha: $git_sha, git_branch: $git_branch, git_dirty: $git_dirty,
          compose: {file: $compose_file, sha256: $compose_sha},
          paths: {file: "paths.json", sha256: $paths_sha},
          images: $images}' > "$bundle/manifest.json"
    jq empty "$bundle/manifest.json" || { err "generated an invalid manifest"; exit 1; }

    # A flat list too, so sha256sum -c works on the VPS. Every path resolves
    # relative to the stack directory, where both verifiers run.
    ( cd "$bundle" && find . -type f ! -name 'checksums.sha256' -print0 \
        | sort -z | xargs -0 -r sha256sum > checksums.sha256 )
    EXPORT_COMPLETE=true
    ok "manifest.json and checksums.sha256 written"

    # ── retention ───────────────────────────────────────────────────────────
    local -a old
    local v
    mapfile -t old < <(bundle_dirs_oldest_first "$BUILD_DIR/$build_name")
    if (( ${#old[@]} > keep )); then
        for v in "${old[@]:0:$(( ${#old[@]} - keep ))}"; do
            rm -rf -- "${BUILD_DIR:?}/$build_name/$v" && info "pruned old bundle $v"
        done
    fi

    banner "BUNDLE READY"
    field "version" "$version"
    field "path"    "${bundle#"$ROOT_DIR"/}"
    field "size"    "$(du -sh "$bundle" | cut -f1)"
}

# export_build_image <key> <tag> — one image from docker/<key>.Dockerfile. Images
# build one at a time: two Rust builds at once would run this machine out of
# memory.
export_build_image() {
    local key="$1" tag="$2"
    local -a build_args=()
    [[ -z "${CARGO_BUILD_JOBS:-}" ]] || build_args+=(--build-arg "CARGO_BUILD_JOBS=$CARGO_BUILD_JOBS")
    DOCKER_BUILDKIT=1 docker build "${build_args[@]}" -f "$ROOT_DIR/docker/$key.Dockerfile" -t "$tag" "$ROOT_DIR" \
        || { err "docker build failed for $key"; exit 1; }
    ok "image built"
}

# The cheap mistakes that build fine and ship broken.
export_assert_build_inputs() {
    local stack="$1" paths_file="$2" key archive
    grep -q '^\[profile\.release\]' "$ROOT_DIR/Cargo.toml" \
        || { err "Cargo.toml has no [profile.release] section"; exit 1; }
    # The VPS loads what the contract lists and this file builds what stacks.sh
    # lists: a difference ships an image nothing starts, or starts one not shipped.
    [[ "$(stack_images "$stack")" == "$(jq -r '.images[] | "\(.key):\(.archive)"' "$paths_file")" ]] \
        || { err "stacks.sh and paths.json list different images"; exit 1; }
    while IFS=: read -r key archive; do
        [[ -f "$ROOT_DIR/docker/$key.Dockerfile" ]] || { err "no docker/$key.Dockerfile for $archive"; exit 1; }
    done < <(stack_images "$stack")
    # sqlx::migrate! embeds every .sql file at compile time, so the app's build
    # context must carry them or the schema ships short.
    grep -q 'COPY migrations' "$ROOT_DIR/docker/app.Dockerfile" \
        || { err "docker/app.Dockerfile does not COPY migrations; sqlx::migrate! cannot embed them"; exit 1; }
    grep -q 'sqlx::migrate!' "$ROOT_DIR/crates/ssp-app/src/db.rs" \
        || { err "crates/ssp-app/src/db.rs no longer embeds the migrations"; exit 1; }
    ok "$(find "$ROOT_DIR/migrations" -maxdepth 1 -name '*.sql' -type f | wc -l) migration(s) to embed"
}

# export_accept_image <stack> <key> <tag> <uid> — prove the image starts before it
# is archived. Under the compose file's hardening, without configuration and
# without the market data mounted, it must report a configuration fault and STAY
# UP: rolling back cannot fix a missing setting or a missing mount, so neither may
# look like a crash to the deploy gate.
export_accept_image() {
    local stack="$1" key="$2" tag="$3" uid="$4" name out state line user group
    section "RUNTIME ACCEPTANCE" "$key"
    step "starts without configuration, reports it, and stays up"
    name="ssp-accept-$key-$$"
    docker rm -f "$name" >/dev/null 2>&1 || true
    docker run -d --name "$name" --network none --read-only --tmpfs /tmp --cap-drop ALL \
        --security-opt no-new-privileges:true "$tag" >/dev/null 2>&1 \
        || { err "$key would not start at all"; exit 1; }
    sleep 6
    out="$(docker logs "$name" 2>&1 || true)"
    # Not "|| echo missing": docker prints an empty line for a missing container.
    state="$(docker inspect -f '{{.State.Status}}' "$name" 2>/dev/null)" || state=missing
    docker rm -f "$name" >/dev/null 2>&1 || true

    while IFS= read -r line; do
        grep -qF "$line" <<<"$out" || {
            err "$key did not log: $line"; head -8 <<<"$out" >&2; exit 1; }
        ok "logged: $line"
    done < <(stack_image_accept "$stack" "$key")
    [[ "$state" == running ]] || {
        err "$key is $state on missing configuration; it must stay up"
        head -8 <<<"$out" >&2; exit 1; }
    ok "still running after 6 s"

    step "runs as uid $uid"
    user="$(docker run --rm --network none --entrypoint id "$tag" -u 2>/dev/null || echo unknown)"
    group="$(docker run --rm --network none --entrypoint id "$tag" -g 2>/dev/null || echo unknown)"
    [[ "$user:$group" == "$uid:$uid" ]] || { err "$key runs as $user:$group, not $uid:$uid"; exit 1; }
    ok "runs as $user:$group"
    [[ "$key" != worker ]] || export_assert_worker_source "$tag"
}

export_assert_worker_source() {
    local tag="$1" copies built tree
    step "installs this tree's ssp_worker, once"
    copies="$(docker run --rm --network none --entrypoint sh "$tag" -c \
        'find / -xdev -type d -name ssp_worker 2>/dev/null')" || true
    [[ "$(wc -l <<<"$copies")" -eq 1 ]] \
        || { err "$tag holds more than one ssp_worker: ${copies//$'\n'/, }"; exit 1; }
    built="$(docker run --rm --network none --entrypoint sh "$tag" -c \
        'cd "$(python -I -c "import os, ssp_worker; print(os.path.dirname(ssp_worker.__file__))")" \
            && find . -type f ! -path "*/__pycache__/*" -print0 | LC_ALL=C sort -z | xargs -0 sha256sum')" \
        || { err "$tag does not import ssp_worker"; exit 1; }
    tree="$(cd "$ROOT_DIR/python/ssp_worker" \
        && find . -type f ! -path '*/__pycache__/*' -print0 | LC_ALL=C sort -z | xargs -0 sha256sum)"
    [[ "$built" == "$tree" ]] || {
        err "$tag installs another ssp_worker than python/ssp_worker"
        diff <(printf '%s\n' "$built") <(printf '%s\n' "$tree") | head -6 >&2 || true
        exit 1; }
    ok "$(wc -l <<<"$built") files, one copy, as python/ssp_worker"
}

export_stage_files() {
    local stack="$1" paths_file="$2" bundle="$3"
    local src="$RM_DIR/stacks/$stack"
    local compose_name deploy_name rollback_name guide_name
    compose_name="$(stack_attr "$stack" compose)"
    deploy_name="$(stack_attr "$stack" deploy)"
    rollback_name="$(stack_attr "$stack" rollback)"
    guide_name="$(stack_attr "$stack" guide)"

    export_assert_env_keys "$src/.env.example"
    export_assert_env_reaches_compose "$src/.env.example" "$src/$compose_name"

    cp "$src/$compose_name"  "$bundle/$compose_name"
    cp "$src/$deploy_name"   "$bundle/$deploy_name"
    cp "$src/$rollback_name" "$bundle/$rollback_name"
    cp "$src/.env.example"   "$bundle/.env.example"
    [[ -f "$src/$guide_name" ]] && cp "$src/$guide_name" "$bundle/$guide_name"
    # The shared runtime travels with every bundle, so the stack directory on
    # the VPS is self-sufficient over nothing but SSH.
    cp "$RM_DIR/stacks/_shared/_ssp_lib.sh" "$RM_DIR/stacks/_shared/_ssp_deploy.sh" \
       "$RM_DIR/stacks/_shared/_ssp_rollback.sh" "$bundle/"
    chmod +x "$bundle/$deploy_name" "$bundle/$rollback_name"

    # paths.json is copied byte for byte — never generated here.
    cp "$paths_file" "$bundle/paths.json"
    ok "staged compose, scripts, .env.example and paths.json"
}

# The stack's .env.example and the app's documented variables must declare the
# same keys. A reference file that lies is worse than none, and nothing else
# would catch it. Compared on names only: values differ on purpose.
export_assert_env_keys() {
    local stack_example="$1" app_example="$ROOT_DIR/config/env.example" drift
    [[ -f "$app_example" ]] || { warn "no config/env.example to compare against"; return 0; }
    env_keys() { grep -oE '^[A-Za-z_][A-Za-z0-9_]*=' "$1" | tr -d '=' | sort -u; }
    if ! drift="$(diff <(env_keys "$app_example") <(env_keys "$stack_example"))"; then
        err "the stack .env.example declares different variables than config/env.example"
        sed 's/^</  only in config:  /; s/^>/  only in stack: /' <<<"$drift" >&2
        exit 1
    fi
    ok ".env.example key sets agree ($(env_keys "$app_example" | wc -l) variables)"
}

# Compose hands each container only the keys it names, so a key documented in
# .env.example and named by no service would be set by the operator and read by
# nothing. Two are unnamed on purpose: no code reads SSP_CANDLES_DIR before C1,
# and SSP_DEV_ACCESS_EMAIL is for local development only.
export_assert_env_reaches_compose() {
    local example="$1" compose_file="$2" key missing=''
    while IFS= read -r key; do
        case "$key" in SSP_CANDLES_DIR|SSP_DEV_ACCESS_EMAIL) continue ;; esac
        grep -qE "^[[:space:]]+$key:" "$compose_file" || missing+=" $key"
    done < <(grep -oE '^[A-Za-z_][A-Za-z0-9_]*=' "$example" | tr -d '=' | sort -u)
    [[ -z "$missing" ]] || { err "no service in the compose file names:$missing"; exit 1; }
    ok "every .env.example key reaches a container"
}

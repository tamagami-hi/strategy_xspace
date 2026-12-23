#!/usr/bin/env bash
set -euo pipefail

usage() {
    printf 'usage: %s push|pull_request [--all] < changed-paths\n' "${0##*/}" >&2
    exit 2
}

[[ $# -ge 1 ]] || usage
EVENT="$1"
ALL=false
[[ "$EVENT" == push || "$EVENT" == pull_request ]] || usage
[[ "${2:-}" == --all ]] && ALL=true

declare -A RUN=([rust]=false [python]=false [dashboard]=false [e2e]=false [image_app]=false [image_feed]=false [image_worker]=false)

in_group() {
    local path="$1" group="$2"
    case "$group:$path" in
        docs:docs/manual/*) return 1 ;;
        docs:docs/* | docs:.gitignore) return 0 ;;
        docs:*/*) return 1 ;;
        docs:*.md) return 0 ;;
        ui:ui/* | ui:.nvmrc) return 0 ;;
        manual:docs/manual/*) return 0 ;;
        python:python/* | python:tests/python/*) return 0 ;;
        release:release_manager/* | release:tests/release/*) return 0 ;;
        rust:crates/* | rust:Cargo.toml | rust:Cargo.lock | rust:rust-toolchain.toml) return 0 ;;
        rust:tests/unit/* | rust:tests/integration/*) return 0 ;;
        docker:docker/* | docker:.dockerignore) return 0 ;;
        tests:tests/unit/* | tests:tests/integration/* | tests:tests/python/*) return 0 ;;
        ci:.github/* | ci:tools/ci/* | ci:tests/ci/*) return 0 ;;
        app:docker/app.Dockerfile | app:ui/* | app:docs/manual/* | app:migrations/*) return 0 ;;
        app:Cargo.toml | app:Cargo.lock | app:crates/*) return 0 ;;
        feed:docker/feed.Dockerfile | feed:Cargo.toml | feed:Cargo.lock | feed:crates/*) return 0 ;;
        worker:docker/worker.Dockerfile | worker:python/*) return 0 ;;
        context:.dockerignore) return 0 ;;
    esac
    return 1
}

in_any() {
    local path="$1" group
    shift
    for group in "$@"; do
        in_group "$path" "$group" && return 0
    done
    return 1
}

runs_unless() {
    local job="$1" path="$2"
    shift 2
    in_any "$path" "$@" || RUN[$job]=true
}

image() {
    local key="$1" path="$2"
    if [[ "$EVENT" == pull_request ]]; then
        [[ "$path" == "docker/$key.Dockerfile" ]] && RUN[image_$key]=true
    else
        in_group "$path" "$key" && RUN[image_$key]=true
    fi
    in_group "$path" context && RUN[image_$key]=true
    return 0
}

while IFS= read -r path; do
    [[ -n "$path" ]] || continue
    if in_group "$path" ci; then
        ALL=true
        continue
    fi
    runs_unless rust "$path" docs ui python release docker
    runs_unless python "$path" docs ui manual release rust docker
    runs_unless dashboard "$path" docs python release rust docker
    runs_unless e2e "$path" docs release docker tests
    image app "$path"
    image feed "$path"
    image worker "$path"
done

if [[ "$ALL" == true ]]; then
    for job in "${!RUN[@]}"; do RUN[$job]=true; done
fi

IMAGES=false
[[ "${RUN[image_app]}" == true || "${RUN[image_feed]}" == true || "${RUN[image_worker]}" == true ]] && IMAGES=true
for job in rust python dashboard e2e image_app image_feed image_worker; do
    printf '%s=%s\n' "$job" "${RUN[$job]}"
done
printf 'images=%s\n' "$IMAGES"

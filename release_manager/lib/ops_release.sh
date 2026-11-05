#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# ops_release.sh — cut a release: one version in Cargo.toml, Cargo.lock and a
# git tag, moved together and pushed together, so they never disagree.
#
#   release patch|minor|major [--yes] [--no-push]
#
#   1. Refuse unless the tree is clean, on a branch, not behind its remote,
#      and the next version's tag is new.
#   2. Bump [workspace.package] version in Cargo.toml and the crates' Cargo.lock
#      entries.
#   3. Commit exactly those two files: "chore(release): vX.Y.Z".
#   4. Tag that commit vX.Y.Z (annotated).
#   5. Push the branch and the tag in one atomic push (unless --no-push).
#
# Nothing is built: Export on that commit then builds X.Y.Z instead of a dev
# label. The commit uses the repository's git identity.
# ─────────────────────────────────────────────────────────────────────────────

# release_target <current> <patch|minor|major> — the version a release cuts.
release_target() {
    case "$2" in
        major|minor|patch) bump_version "$1" "$2" ;;
        *) return 1 ;;
    esac
}

# release_remote <root> <branch> — "<remote> <remote branch>" to push to: the
# branch's upstream, else origin with the same branch name. Empty if neither.
release_remote() {
    local root="$1" branch="$2" upstream
    upstream="$(git -C "$root" rev-parse --abbrev-ref --symbolic-full-name '@{u}' 2>/dev/null || true)"
    if [[ -n "$upstream" ]]; then
        printf '%s %s\n' "${upstream%%/*}" "${upstream#*/}"
    elif git -C "$root" remote get-url origin >/dev/null 2>&1; then
        printf 'origin %s\n' "$branch"
    fi
}

# release_up_to_date <root> <remote> <remote branch> — fetch, then refuse if
# the remote branch has commits this branch lacks (a push would be refused).
release_up_to_date() {
    local root="$1" remote="$2" remote_branch="$3"
    git -C "$root" fetch --quiet "$remote" 2>/dev/null \
        || { err "could not reach $remote; nothing changed"; return 1; }
    if git -C "$root" rev-parse -q --verify "refs/remotes/$remote/$remote_branch" >/dev/null; then
        git -C "$root" merge-base --is-ancestor "refs/remotes/$remote/$remote_branch" HEAD \
            || { err "$remote/$remote_branch has commits this branch lacks; pull first"; return 1; }
    fi
}

# Puts the two version files back when a release stops before its commit.
restore_versions() {
    git -C "$ROOT_DIR" checkout -q -- Cargo.toml Cargo.lock
}

op_release() {
    local part='' yes=false push=true
    while (($#)); do
        case "$1" in
            major|minor|patch) part="$1"; shift ;;
            --yes) yes=true; shift ;;
            --no-push) push=false; shift ;;
            *) err "unknown release option: $1 (patch, minor or major, then --yes or --no-push)"; exit 1 ;;
        esac
    done
    [[ -n "$part" ]] || { err "say which part to bump: release patch|minor|major"; exit 1; }

    local c
    for c in git cargo; do
        command -v "$c" >/dev/null || { err "$c is required"; exit 1; }
    done

    local cargo_toml="$ROOT_DIR/Cargo.toml" current target latest branch remote='' remote_branch=''
    current="$(cargo_version "$cargo_toml")" || exit 1
    assert_semver "$current" || exit 1
    target="$(release_target "$current" "$part")" || exit 1
    latest="$(latest_release_tag "$ROOT_DIR")"

    banner "RELEASE · $part · v$target"
    field "Cargo.toml"  "$current → $target"
    field "latest tag"  "$(release_label "$latest")"

    # ── preconditions: nothing changes unless all of them hold ──────────────
    branch="$(git -C "$ROOT_DIR" symbolic-ref --short -q HEAD 2>/dev/null)" \
        || { err "HEAD is detached; check out the branch to release"; exit 1; }
    field "branch"      "$branch"
    if git_dirty "$ROOT_DIR"; then
        err "the tree has uncommitted changes; commit or stash them first"
        exit 1
    fi
    if git -C "$ROOT_DIR" rev-parse -q --verify "refs/tags/v$target" >/dev/null; then
        err "tag v$target already exists; Cargo.toml and the tags disagree"
        exit 1
    fi
    if [[ -n "$latest" ]] && ! version_gt "$target" "$latest"; then
        err "v$target is not above the latest release v$latest; Cargo.toml is behind the tags"
        exit 1
    fi
    if [[ "$push" == true ]]; then
        read -r remote remote_branch <<<"$(release_remote "$ROOT_DIR" "$branch")"
        [[ -n "$remote" ]] || { err "no upstream and no origin to push to (or use --no-push)"; exit 1; }
        field "push to"     "$remote $remote_branch"
        release_up_to_date "$ROOT_DIR" "$remote" "$remote_branch" || exit 1
    else
        field "push to"     "nowhere (--no-push)"
    fi

    if [[ "$yes" != true ]]; then
        [[ "$UI_INTERACTIVE" == true ]] || { err "no terminal to confirm on: add --yes"; exit 1; }
        local what="bump $current → $target, commit and tag v$target on $branch"
        [[ "$push" == true ]] && what="$what, then push to $remote"
        confirm "$what?" || { warn "cancelled"; exit 1; }
    fi

    # ── version files and the release commit ───────────────────────────────
    step "Cargo.toml → $target"
    set_cargo_version "$cargo_toml" "$target" || { err "could not rewrite Cargo.toml"; restore_versions; exit 1; }
    [[ "$(cargo_version "$cargo_toml")" == "$target" ]] \
        || { err "Cargo.toml did not take the new version"; restore_versions; exit 1; }
    step "Cargo.lock"
    (cd "$ROOT_DIR" && cargo update --workspace --offline --quiet) \
        || { err "cargo could not update Cargo.lock"; restore_versions; exit 1; }

    local changed
    changed="$(git -C "$ROOT_DIR" status --porcelain | awk '{print $2}' | sort | tr '\n' ' ')"
    if [[ "$changed" != "Cargo.lock Cargo.toml " ]]; then
        err "the release touched more than Cargo.toml and Cargo.lock: $changed"
        restore_versions
        exit 1
    fi
    git -C "$ROOT_DIR" add Cargo.toml Cargo.lock
    git -C "$ROOT_DIR" commit -q -m "chore(release): v$target" \
        -m "Version $current → $target." \
        || { err "the release commit failed"; git -C "$ROOT_DIR" reset -q HEAD -- Cargo.toml Cargo.lock; restore_versions; exit 1; }
    ok "committed $(git -C "$ROOT_DIR" rev-parse --short=9 HEAD)"

    git -C "$ROOT_DIR" tag -a "v$target" -m "v$target" || { err "could not create the tag"; exit 1; }
    ok "tagged v$target"

    # ── push: the branch and the tag land together or not at all ───────────
    if [[ "$push" == true ]]; then
        step "pushing $branch and v$target to $remote"
        if git -C "$ROOT_DIR" push --quiet --atomic "$remote" \
            "HEAD:refs/heads/$remote_branch" "refs/tags/v$target"; then
            ok "pushed $branch and v$target to $remote"
        else
            err "the push failed; the release commit and tag are kept here"
            info "retry with: git push --atomic $remote HEAD:refs/heads/$remote_branch refs/tags/v$target"
            exit 1
        fi
    fi

    banner "RELEASE READY · v$target"
    info "Export on this commit builds $target."
    [[ "$push" == true ]] || info "Not pushed; to publish: git push --atomic origin HEAD:refs/heads/$branch refs/tags/v$target"
}

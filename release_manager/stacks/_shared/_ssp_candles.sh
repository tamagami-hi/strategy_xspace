#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# _ssp_candles.sh — the FYERS candle files a release mounts (E2 T4), checked
# before a deploy or a reload, sourced after _ssp_lib.sh.
#
# The files are tools/fyers's, beonedge's own (folders 775, files 664), so the
# app and the feed read them as other, read-only at /data/candles (E29 T1).
# Nothing here writes or makes them. A rollback never checks them: the release
# it restores may mount none, and an older release must always roll back. A
# reload after one reads that release's compose file, and the feed of a release
# before E29 T1 neither mounts the files nor names them, so it is asked nothing.
# ─────────────────────────────────────────────────────────────────────────────

SSP_CANDLES_GATE='def target: "/data/candles";
def reads_none: ((.volumes // []) | any(.target == target or .source == $candles) | not)
  and ((.environment // {}) | has("SSP_CANDLES_DIR") | not);
def readers: ["app", "feed"];
[
  (.services | to_entries[] | .key as $name | .value.volumes // [] | .[]
    | select(.source == $candles or .target == target)
    | if ($name | IN(readers[])) and .type == "bind" and .source == $candles and .target == target
         and .read_only == true and (.bind.create_host_path // false) == false then empty
      else "\($name): \(.source) is mounted at \(.target), and only the app and the feed may mount the candle root, read-only at \(target), never made by docker" end),
  (readers[] as $name | select($name == "app" or (.services[$name] | reads_none | not))
    | (if ([.services[$name].volumes[]? | select(.target == target)] | length) == 1 then empty
       else "\($name): the candle files are not mounted once at \(target)" end),
      (if .services[$name].environment.SSP_CANDLES_DIR == target then empty
       else "\($name): SSP_CANDLES_DIR is not \(target), where the candle files are mounted" end)),
  (.services | to_entries[] | select(.key | IN(readers[]) | not) | select(.value.environment // {} | has("SSP_CANDLES_DIR"))
    | "\(.key): names SSP_CANDLES_DIR, which the app and the feed alone read")
] | join("; ")'

# ssp_mounts_candles <compose file> — whether that release mounts the candle
# files. The releases before E2 T4 mount none, so none is asked of them.
ssp_mounts_candles() { [[ -f "$1" ]] && grep -q 'SSP_CANDLES_ROOT' "$1"; }

# ssp_candle_modes <root> — the first folder or day file the app cannot read as
# other, with its mode, or nothing. 1MIN is walked, and 1DAY's year files when
# that folder exists (E29 T5), and only .bin.zst files are asked of: a .partial
# or the downloader's own folders are never read. A cold walk of beonedge's
# 1MIN took 78 s on 2026-12-07, a warm one 1 s.
ssp_candle_modes() {
    local root="$1" found folders=("$1/1MIN")
    [[ -d "$root/1DAY" ]] && folders+=("$root/1DAY")
    found="$(find "$root" -maxdepth 0 ! -perm -005 -printf '%p is mode %m' -quit)"
    [[ -n "$found" ]] || found="$(find "${folders[@]}" \( -type d ! -perm -005 -printf '%p is mode %m' -quit \) \
        -o \( -type f -name '*.bin.zst' ! -perm -004 -printf '%p is mode %m' -quit \))" \
        || die "could not walk the candle files under $root"
    printf '%s' "$found"
}

# ssp_assert_candles — before a deploy or a reload: the contract names the root,
# it holds 1MIN, the app can read every folder and day file in it, and compose's
# reading of this release's file mounts it in the app and the feed alone,
# each once and read-only.
ssp_assert_candles() {
    local root="${P[data_candles]:-}" found problems
    ssp_mounts_candles "${P[compose_file]}" || return 0
    [[ -n "$root" ]] || die "this release mounts the candle files, and paths.json has no data.candles_root"
    [[ -d "$root" ]] || die "candle root missing: $root — tools/fyers writes it, and nothing here makes it"
    [[ -d "$root/1MIN" ]] || die "no 1MIN folder in the candle root $root"
    found="$(ssp_candle_modes "$root")"
    [[ -z "$found" ]] || die "refusing the candle files: $found, and the app reads them as other," \
        "so every folder needs o+rx and every .bin.zst o+r"
    problems="$(compose config --format json | jq -r --arg candles "$root" "$SSP_CANDLES_GATE" 2>/dev/null)" \
        || die "the candle gate could not read the compose file"
    [[ -z "$problems" ]] || die "refusing the candle mount: $problems"
    ok "candle files: $root readable as other, read-only at /data/candles in the app and the feed alone"
}

#!/usr/bin/env bash
# The FYERS top-up as a queue (the operator, 2026-12-23): from 2 December to the current day, MCX included, until the
# operator stops it. Each line of _state/topup.queue is one `topup --stage` call; a line leaves when it is done. Each
# stage's download is followed by all its day files, one conversion at a time, in the background; what waits is in
# _state/topup.convert, and the next start goes on with it. When the queue is empty and a newer weekday is over, a new
# round begins. Deletes no data. One copy at a time.
# Stop it: tmux kill-session -t fyers-topup
set -uo pipefail

say() { printf '%s %s\n' "$(date '+%F %T')" "$*" | tee -a "$O/_state/topup.log"; }
valid_from() {
  local cut
  cut=$(date -d 'today 06:30' +%s)
  (($(date +%s) < cut)) && cut=$(date -d 'yesterday 06:30' +%s)
  echo "$cut"
}
wait_login() {
  local told=no saved
  while :; do
    saved=$(stat -c %Y "$FYERS_TOKEN" 2>/dev/null || echo 0)
    ((saved >= $(valid_from) && saved > newer_than)) && return
    [[ $told == yes ]] || {
      say "waiting for the day's FYERS login"
      told=yes
    }
    sleep 10
  done
}
# The guard stops at the second warning of a day, and its count starts again at midnight. Never reset it here.
next_day() {
  local until
  until=$(date -d 'tomorrow 00:01' +%s)
  say "FYERS' limit guard holds until midnight; going on at $(date -d "@$until" '+%F %T')"
  sleep $((until - $(date +%s)))
}
guard_holds() {
  python3 -c 'import datetime, json, sys; g = json.load(open(sys.argv[1])); sys.exit(not (g["date"] == str(datetime.date.today()) and g["count"] >= 2))' "$O/_state/limits.json"
}
over() { if ((10#$(date +%H) >= 16)); then date +%F; else date -d yesterday +%F; fi; }
weekday_over() {
  local d
  d=$(over)
  while (($(date -d "$d" +%u) > 5)); do d=$(date -d "$d - 1 day" +%F); done
  echo "$d"
}
first_line() { grep -m1 . "$1" 2>/dev/null || true; }
added() { flock "$1.lock" bash -c 'printf "%s\n" "$2" >> "$1"' _ "$1" "$2"; }
finished() {
  flock "$1.lock" python3 - "$1" "$2" <<'PY'
import os, sys
path, done = sys.argv[1:]
lines = [l for l in open(path).read().splitlines() if l.strip()]
if done in lines:
    lines.remove(done)
with open(path + ".partial", "w") as f:
    f.write("".join(l + "\n" for l in lines))
os.replace(path + ".partial", path)
PY
}
converted() {
  local label=$1 log="$O/_state/frames/$2" code
  shift 2
  (
    ulimit -v "$MEMORY_KB"
    exec nice -n 15 ionice -c 3 python3 -m tools.fyers "$@"
  ) >>"$log" 2>&1
  code=$?
  say "$label: $1 exit $code: $(tail -1 "$log")"
}
left_names() { sed -E 's/^[A-Z]+:([^ ]+)-[A-Z0-9]+ .*$/\1/' "$O/_state/left-fno.txt"; }
day_files() {
  local stage=$1 to=$2 name left=()
  local label="stage $stage" log="topup-stage$stage.log"
  say "$label: writing day files to $to"
  case $stage in
    1)
      converted "$label" "$log" frames --stage 1 --from "$FROM" --to "$to"
      converted "$label" "$log" expiries --from "$FROM" --to "$to"
      converted "$label" "$log" fno --from "$FROM" --to "$to"
      ;;
    2 | 4)
      converted "$label" "$log" frames --stage "$stage" --from "$FROM" --to "$to"
      converted "$label" "$log" fno --from "$FROM" --to "$to"
      ;;
    3) converted "$label" "$log" frames --stage 3 --from "$FROM" --to "$to" ;;
    6 | 7) converted "$label" "$log" fno --exchange MCX --from "$MCX_FROM" --to "$to" ;;
    8)
      converted "$label" "$log" frames --stage 8 --from "$NSE_FROM" --to "$to"
      while read -r name; do left+=(--underlying "$name"); done < <(left_names)
      ((${#left[@]} == 0)) || converted "$label" "$log" fno --exchange NSE "${left[@]}" --from "$NSE_FROM" --to "$to"
      ;;
  esac
}
convert_waiting() {
  (
    flock 8
    local line stage to
    while line=$(first_line "$CONVERT") && [[ -n $line ]]; do
      read -r stage to <<<"$line"
      day_files "$stage" "$to"
      finished "$CONVERT" "$line"
    done
  ) 8>"$O/_state/topup-frames.lock" 9>&-
}
year_files() {
  local years=(--year 2026)
  [[ $(date +%Y) == 2026 ]] || years+=(--year "$(date +%Y)")
  (
    flock 8
    converted "daily files" topup-days.log days "${years[@]}"
  ) 8>"$O/_state/topup-frames.lock" 9>&-
}

main() {
  local line args code
  cd "${FYERS_VPS_FOLDER:-/srv/dev_stack/HISTORICAL_DATA}" || exit 1
  export FYERS_OUT="${FYERS_OUT:-/srv/data/DATA_DOWNLOADER/OHLC}" FYERS_TOKEN="${FYERS_TOKEN:-$HOME/.config/fyers/token.json}"
  O=$FYERS_OUT QUEUE=$FYERS_OUT/_state/topup.queue ROUND=$FYERS_OUT/_state/topup.round CONVERT=$FYERS_OUT/_state/topup.convert
  FROM=2026-12-03 NSE_FROM=2018-10-10 MCX_FROM=2018-10-11 MEMORY_KB="${MEMORY_KB:-3000000}" newer_than=0
  exec 9>"$O/_state/topup.lock"
  flock -n 9 || {
    echo "already running"
    exit 1
  }
  if [[ -n $(first_line "$CONVERT") ]]; then convert_waiting 9>&- & fi
  if guard_holds; then next_day; fi
  while :; do
    line=$(first_line "$QUEUE")
    if [[ -z $line ]]; then
      wait
      year_files
      say "the round to $(cat "$ROUND" 2>/dev/null) is done; the next begins when a newer weekday is over"
      until [[ $(weekday_over) > $(cat "$ROUND" 2>/dev/null) ]]; do sleep 60; done
      printf '1\n2\n3\n6\n4\n7\n' >"$QUEUE"
      weekday_over >"$ROUND"
      say "a new round, to $(cat "$ROUND")"
      continue
    fi
    wait_login
    if ! compgen -G "$O/_raw/masters/$(date +%F)/MCX_COM.csv*" >/dev/null; then
      python3 -m tools.fyers masters || {
        say "the symbol lists did not come; again in a minute"
        sleep 60
        continue
      }
    fi
    read -r -a args <<<"$line"
    say "stage $line: download starts"
    python3 -m tools.fyers topup --stage "${args[@]}" --workers "${WORKERS:-5}" --per-minute 300
    code=$?
    say "stage $line: download exit $code"
    case $code in
      0)
        added "$CONVERT" "${args[0]} $(over)"
        finished "$QUEUE" "$line"
        convert_waiting 9>&- &
        ;;
      3) newer_than=$(date +%s) ;;
      5) sleep 60 ;;
      4) next_day ;;
      *)
        if [[ $(first_line "$QUEUE") != "$line" ]]; then
          say "the queue changed; going on with it"
        else
          say "stopped: exit $code"
          exit "$code"
        fi
        ;;
    esac
  done
}

main "$@"

#!/usr/bin/env bash
# The FYERS top-up as a queue (the operator, 2026-12-23): from 2 December to the current day, MCX included, until the
# operator stops it. Each line of _state/topup.queue is one `topup --stage` call; a line leaves when it is done. Each
# stage's download is followed by all its day files, one conversion at a time, in the background; what waits is in
# _state/topup.convert, and the next start goes on with it. When the queue is empty and a newer weekday is over, a new
# round begins. Deletes no data. One copy at a time.
# LAST_DAY is FYERS' last day (SRC-31): no round, download or day file goes over it, whatever the clock says. FYERS gives
# an expired contract only the day after, so once that day is over too the last round goes to LAST_DAY once more, noted in
# _state/topup.last-round, and after it the queue ends.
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
earlier() { if [[ $1 < $2 ]]; then echo "$1"; else echo "$2"; fi; }
finished_day() { if ((10#$(date +%H) >= 16)); then date +%F; else date -d yesterday +%F; fi; }
past_the_last() { [[ $(finished_day) > $LAST_DAY ]]; }
over() { earlier "$(finished_day)" "$LAST_DAY"; }
weekday_over() {
  local d
  d=$(over)
  while (($(date -d "$d" +%u) > 5)); do d=$(date -d "$d - 1 day" +%F); done
  echo "$d"
}
round_due() { past_the_last || [[ $(weekday_over) > $(cat "$ROUND" 2>/dev/null) ]]; }
# A line may name an earlier day of its own.
line_to() {
  local to word before=
  to=$(over)
  for word in "$@"; do
    if [[ $before == --to ]]; then to=$(earlier "$to" "$word"); fi
    if [[ $word == --to=* ]]; then to=$(earlier "$to" "${word#--to=}"); fi
    before=$word
  done
  echo "$to"
}
first_line() { grep -m1 . "$1" 2>/dev/null || true; }
added() {
  (
    flock 7
    printf '%s\n' "$2" >>"$1"
  ) 7>"$1.lock"
}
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
  local stage=$1 to name left=()
  to=$(earlier "$2" "$LAST_DAY")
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
  local last years=(--year 2026)
  last=$(over)
  [[ ${last%%-*} == 2026 ]] || years+=(--year "${last%%-*}")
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
  LAST_ROUND=$FYERS_OUT/_state/topup.last-round LAST_DAY=2026-12-31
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
      if [[ -s $LAST_ROUND ]]; then
        say "the last round is done, and with it FYERS' work: no day after $LAST_DAY is asked or written; the queue ends"
        exit 0
      fi
      if [[ $(cat "$ROUND" 2>/dev/null) == "$LAST_DAY" ]]; then
        say "the round to $LAST_DAY is done; the last one goes there once more when the day after it is over"
      else
        say "the round to $(cat "$ROUND" 2>/dev/null) is done; the next begins when a newer weekday is over"
      fi
      until round_due || [[ -n $(first_line "$QUEUE") ]]; do sleep 60; done
      [[ -z $(first_line "$QUEUE") ]] || continue
      printf '1\n2\n3\n6\n4\n7\n' >"$QUEUE"
      weekday_over >"$ROUND"
      if past_the_last; then
        date +%F >"$LAST_ROUND"
        say "the last round, to $(cat "$ROUND"), for what expired that day as well"
      else
        say "a new round, to $(cat "$ROUND")"
      fi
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
    python3 -m tools.fyers topup --stage "${args[@]}" --to "$(line_to "${args[@]}")" --workers "${WORKERS:-5}" --per-minute 300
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

#!/usr/bin/env bash
set -uo pipefail

ist_offset=19800
day_seconds=86400
six_oclock=21600
half_past_six=23400
poll_seconds=30
retry_seconds=60
kill_after=300
session="fyers-daily"
paced=(--workers 3 --per-minute 300)
lists=(2026-11 2023-05 2020-03)

say() {
  local line
  line="$(TZ=IST-5:30 date '+%F %T') $*"
  printf '%s\n' "$line"
  printf '%s\n' "$line" >>"$log_file"
}

now() {
  date +%s
}

clock() {
  TZ=IST-5:30 date -d "@$1" '+%F %H:%M'
}

midnight_of() {
  echo $(((($1 + ist_offset) / day_seconds) * day_seconds - ist_offset))
}

stop_after() {
  local six
  six=$(($(midnight_of "$1") + six_oclock))
  if [ "$1" -ge "$six" ]; then
    six=$((six + day_seconds))
  fi
  echo "$six"
}

dies_at_half_past_six() {
  local into
  into=$(($1 - $(midnight_of "$1")))
  [ "$into" -ge "$six_oclock" ] && [ "$into" -lt "$half_past_six" ]
}

step() {
  local left
  left=$((stop - $(now)))
  if [ "$left" -le 0 ]; then
    return 124
  fi
  say "run: python3 -m tools.fyers $*"
  timeout -s INT -k "$kill_after" "$left" python3 -B -u -m tools.fyers "$@" 2>&1 | tee -a "$log_file"
  return "${PIPESTATUS[0]}"
}

attempt() {
  local code
  while true; do
    step "$@"
    code=$?
    case "$code" in
      0) return 0 ;;
      3) say "exit 3 from $1: FYERS wants a new login; waiting for one"; return 3 ;;
      4) say "exit 4 from $1: a rate-limit breach or the daily stop; downloads wait for the next IST day"; return 4 ;;
      5) say "exit 5 from $1: the network; again in a minute"; sleep "$retry_seconds" ;;
      124 | 137) say "exit $code from $1: the 06:00 IST stop"; return 124 ;;
      *) say "exit $code from $1: logged; going on to the next step"; return 1 ;;
    esac
  done
}

greeks_lists() {
  local name list marker code
  for name in "${lists[@]}"; do
    list="$lists_folder/greeks-again-list-$name.json"
    marker="$markers/greeks-again-list-$name.done"
    if [ -f "$marker" ]; then
      say "greeks-again-list-$name.json finished before ($(cat "$marker")); skipped"
      continue
    fi
    if [ ! -f "$list" ]; then
      say "no list at $list; skipped"
      continue
    fi
    attempt greeks-again --list "$list" --out "$out" --token "$token" "${paced[@]}"
    code=$?
    if [ "$code" -eq 0 ]; then
      printf 'exit 0 at %s IST\n' "$(clock "$(now)")" >"$marker"
    fi
    if [ "$code" -gt 1 ]; then
      return "$code"
    fi
  done
  return 0
}

round() {
  local code
  attempt masters --out "$out"
  code=$?
  if [ "$code" -gt 1 ]; then
    return "$code"
  fi
  attempt seconds "${paced[@]}" --out "$out" --token "$token"
  code=$?
  if [ "$code" -gt 1 ]; then
    return "$code"
  fi
  greeks_lists
  code=$?
  if [ "$code" -eq 0 ]; then
    say "the round is done; waiting for the next login"
  fi
  return "$code"
}

handle() {
  local mtime=$1 midnight
  if dies_at_half_past_six "$mtime"; then
    say "the token written at $(clock "$mtime") IST dies at 06:30: log in again after 06:30"
    return
  fi
  stop=$(stop_after "$mtime")
  if [ "$(now)" -ge "$stop" ]; then
    say "the login of $(clock "$mtime") IST is past its 06:00 stop; waiting for a new login"
    return
  fi
  say "login at $(clock "$mtime") IST: downloading until $(clock "$stop") IST"
  while true; do
    round
    if [ "$?" -ne 4 ]; then
      return
    fi
    midnight=$(($(midnight_of "$(now)") + day_seconds))
    if [ "$midnight" -ge "$stop" ]; then
      say "the next IST day starts after the 06:00 stop; waiting for a new login"
      return
    fi
    say "waiting until $(clock "$midnight") IST"
    sleep $((midnight - $(now)))
  done
}

start_session() {
  local self
  self="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
  if tmux has-session -t "=$session" 2>/dev/null; then
    echo "tmux session $session already runs: it starts the downloads for this login"
    return 0
  fi
  tmux new-session -d -s "$session" "bash -l '$self'" || return
  echo "tmux session $session started: it runs $self"
}

handled() {
  local last
  last="$(cat "$last_file" 2>/dev/null || true)"
  case "$last" in
    '' | *[!0-9]*) echo 0 ;;
    *) echo "$last" ;;
  esac
}

main() {
  local once=0 here mtime
  if [ "${1:-}" = "start" ]; then
    start_session
    return
  fi
  if [ "${1:-}" = "--once" ]; then
    once=1
  fi
  here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
  out="${FYERS_OUT:-/srv/data/DATA_DOWNLOADER/OHLC}"
  token="${FYERS_TOKEN:-/home/beonedge/.config/fyers/token.json}"
  lists_folder="${FYERS_GREEKS_LISTS:-/srv/backup/STRATEGY_SPACE/fyers-check}"
  markers="$out/_state/after-login"
  log_file="$out/_state/after-login.log"
  last_file="$out/_state/after-login.last"
  mkdir -p "$markers" || return 1
  cd "$here/../.." || return 1
  exec 9>"$out/_state/loop.lock"
  if ! flock -n 9; then
    say "waiting for $out/_state/loop.lock: the old loop.sh or another after-login.sh holds it"
    flock 9
  fi
  say "after-login loop (pid $$) watching $token"
  while true; do
    mtime="$(stat -c %Y "$token" 2>/dev/null || true)"
    if [ -n "$mtime" ] && [ "$mtime" -gt "$(handled)" ]; then
      handle "$mtime"
      printf '%s\n' "$mtime" >"$last_file"
    elif [ "$once" -eq 1 ]; then
      say "no login since the last one handled"
    fi
    if [ "$once" -eq 1 ]; then
      return 0
    fi
    sleep "$poll_seconds"
  done
}

main "$@"; exit

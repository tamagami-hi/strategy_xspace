#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# remote_state.sh — everything the dashboard and the diagnosis need from the
# VPS, in ONE read-only SSH round trip.
#
# It changes nothing on the VPS. It never reads .env: it reports whether the
# file exists, who owns it and its mode, and nothing else.
#
# Output is key=value lines, read back with rs <key>. A container list is a
# CONTAINERS<< … >> block. Every remote path comes from the validated contract.
# ─────────────────────────────────────────────────────────────────────────────

REMOTE_STATE=''
REMOTE_FETCHED=false

# remote_state_fetch <paths.json> — fill REMOTE_STATE once per menu render.
remote_state_fetch() {
    [[ "$REMOTE_FETCHED" == true ]] && return 0
    REMOTE_FETCHED=true
    local file="$1" a qcmd="bash -s --"
    local -a rargs=(
        "$(paths_get "$file" .vps.root)"
        "$(paths_get "$file" .vps.stack_dir)"
        "$(dirname "$(paths_get "$file" .backup.root)")"
        "$(paths_get "$file" .vps.version_name)"
        "$(paths_get "$file" .vps.env_file)"
        "$(paths_get "$file" .vps.compose_project)"
        "$(paths_get "$file" .backup.rollback_images)"
        "$(paths_get_opt "$file" .database.dump_dir)"
        "$(paths_get_opt "$file" .edge.systemd_unit)"
        "$(paths_get "$file" '.health.http_urls[0]')"
        "$(paths_get "$file" .data.archive_root)"
        "$(paths_get "$file" .data.cache_root)"
        "$(paths_get "$file" .data.uid)"
        "$(paths_get "$file" '.health.http_urls[1]')"
        "$(paths_get "$file" .data.app_data)"
        "$(paths_get_opt "$file" .vps.placeholder_container)"
        "$(paths_get "$file" .data.span_root)"
        "$(paths_get_opt "$file" .data.candles_root)"
    )
    # One argv element per value: the remote shell re-parses the command
    # string, so every value is quoted here.
    for a in "${rargs[@]}"; do
        printf -v a '%q' "$a"
        qcmd+=" $a"
    done

    REMOTE_STATE="$(ssp_ssh "$qcmd" <<'REMOTE' 2>/dev/null || true
set -u
root="$1"; stack_dir="$2"; backup="$3"; version_name="$4"; env_file="$5"
project="$6"; rollbacks="$7"; dumps="$8"; edge_unit="$9"; health_url="${10}"
archive="${11}"; cache="${12}"; data_uid="${13}"; feed_health_url="${14}"
app_data="${15}"; placeholder="${16}"; span="${17}"; candles="${18}"

yn() { if "$@" >/dev/null 2>&1; then echo yes; else echo no; fi; }

echo "REACHABLE=yes"
echo "USER=$(id -un)"
echo "DOCKER=$(yn docker info)"
echo "COMPOSE=$(yn docker compose version)"
for c in jq rsync flock curl sha256sum gzip; do echo "HAS_$c=$(yn command -v "$c")"; done

for pair in "ROOT=$root" "BACKUP=$backup"; do
    key="${pair%%=*}"; dir="${pair#*=}"
    if [[ ! -e "$dir" ]]; then
        echo "${key}_STATE=missing"
    elif [[ -w "$dir" ]]; then
        echo "${key}_STATE=writable"
    else
        echo "${key}_STATE=readonly"
    fi
    echo "${key}_OWNER=$(stat -c '%U:%G %a' "$dir" 2>/dev/null || echo '?')"
done
echo "STACK_PROVISIONED=$(yn test -d "$stack_dir")"
echo "SHIPPED=$(yn test -f "$stack_dir/paths.json")"

if [[ -e "$env_file" ]]; then
    echo "ENV=present"
    echo "ENV_MODE=$(stat -c '%a' "$env_file" 2>/dev/null || echo '?')"
    echo "ENV_OWNER=$(stat -c '%U:%G' "$env_file" 2>/dev/null || echo '?')"
    echo "ENV_EMPTY=$(yn test ! -s "$env_file")"
else
    echo "ENV=missing"
fi

if command -v jq >/dev/null 2>&1 && [[ -f "$stack_dir/$version_name" ]]; then
    echo "LIVE_VERSION=$(jq -r '.version // ""' "$stack_dir/$version_name" 2>/dev/null)"
    echo "LIVE_STATUS=$(jq -r '.status // ""' "$stack_dir/$version_name" 2>/dev/null)"
    echo "LIVE_PREVIOUS=$(jq -r '.previous // ""' "$stack_dir/$version_name" 2>/dev/null)"
    echo "LIVE_AT=$(jq -r '.updated_at // ""' "$stack_dir/$version_name" 2>/dev/null)"
fi

echo "ROLLBACKS=$(find "$rollbacks" -mindepth 1 -maxdepth 1 -type d -printf '%f\n' 2>/dev/null | sort | paste -sd',' -)"
if [[ -n "$dumps" ]]; then
    echo "DUMPS=$(find "$dumps" -maxdepth 1 -type f -name '*.dump' 2>/dev/null | wc -l)"
    echo "LAST_DUMP=$(find "$dumps" -maxdepth 1 -type f -name '*.dump' -printf '%f\n' 2>/dev/null | sort | tail -n1)"
fi

if [[ -n "$edge_unit" ]]; then
    echo "EDGE=$(systemctl is-active "$edge_unit" 2>/dev/null || echo unknown)"
fi
port="${health_url#http://127.0.0.1:}"; port="${port%%/*}"
echo "PORT=$port"
echo "PORT_LISTENING=$(yn sh -c "ss -Htln 'sport = :$port' | grep -q .")"
echo "HEALTH=$(yn curl -fsS -m 3 -o /dev/null "$health_url")"
echo "FEED_HEALTH=$(yn curl -fsS -m 3 -o /dev/null "$feed_health_url")"
if [[ -n "$placeholder" ]] && docker ps -q --filter "name=^${placeholder}\$" 2>/dev/null | grep -q .; then
    echo "PLACEHOLDER=running"
else
    echo "PLACEHOLDER=none"
fi

# The archive's files are uid 10001 mode 0600, so the deploy user can list them
# but not read them. Counting names is all this needs.
if [[ -d "$archive" ]]; then
    echo "ARCHIVE=present"
    echo "ARCHIVE_FILES=$(find "$archive" -maxdepth 3 -type f -name '*.bin.zst' ! -name '.*' 2>/dev/null | wc -l)"
    echo "ARCHIVE_NEWEST=$(find "$archive" -maxdepth 3 -type f -name '*.bin.zst' ! -name '.*' -printf '%f\n' 2>/dev/null | sort | tail -n1)"
else
    echo "ARCHIVE=missing"
fi
# One folder a trade date, under the exchange's own.
if [[ -d "$span" ]]; then
    echo "SPAN=present"
    echo "SPAN_DAYS=$(find "$span" -mindepth 2 -maxdepth 2 -type d -name '[0-9]*-[0-9]*-[0-9]*' 2>/dev/null | wc -l)"
    echo "SPAN_NEWEST=$(find "$span" -mindepth 2 -maxdepth 2 -type d -name '[0-9]*-[0-9]*-[0-9]*' -printf '%f\n' 2>/dev/null | sort | tail -n1)"
    # The containers' uid owns none of it, so what the modes give to others is what
    # it reads: the folders down to the newest day, and that day's files.
    newest="$(find "$span" -mindepth 2 -maxdepth 2 -type d -name '[0-9]*-[0-9]*-[0-9]*' 2>/dev/null | sort | tail -n1)"
    if [[ -z "$newest" ]]; then
        echo "SPAN_READABLE=empty"
    elif [[ -n "$(find "$span" "${newest%/*}" "$newest" -maxdepth 0 ! -uid "$data_uid" ! -perm -o=rx 2>&1)" \
         || -n "$(find "$newest" -type f ! -uid "$data_uid" ! -perm -o=r 2>&1)" ]]; then
        echo "SPAN_READABLE=no"
    else
        echo "SPAN_READABLE=yes"
    fi
else
    echo "SPAN=missing"
fi
# The FYERS candle files are beonedge's and read by the app as other. A full walk
# of 1MIN is the deploy's (78 s cold); this looks three folders deep.
if [[ -z "$candles" ]]; then
    echo "CANDLES=unconfigured"
elif [[ ! -d "$candles" ]]; then
    echo "CANDLES=missing"
elif [[ ! -d "$candles/1MIN" ]]; then
    echo "CANDLES=no-1min"
elif [[ -n "$(find "$candles" -maxdepth 0 ! -perm -005 2>&1)" \
     || -n "$(find "$candles/1MIN" -maxdepth 3 -type d ! -perm -005 2>&1)" ]]; then
    echo "CANDLES=unreadable"
else
    echo "CANDLES=readable"
fi
if [[ -d "$cache" ]]; then
    owner="$(stat -c '%u' "$cache" 2>/dev/null || echo '?')"
    if [[ "$owner" == "$data_uid" ]]; then echo "CACHE=ready"; else echo "CACHE=wrong-owner"; fi
    echo "CACHE_OWNER=$owner"
else
    echo "CACHE=missing"
fi
echo "DISK_CACHE=$(df -h --output=avail "$(dirname "$cache")" 2>/dev/null | tail -n1 | tr -d ' ')"
if [[ -d "$app_data" ]]; then
    owner="$(stat -c '%u' "$app_data" 2>/dev/null || echo '?')"
    if [[ "$owner" == "$data_uid" ]]; then echo "APP_DATA=ready"; else echo "APP_DATA=wrong-owner"; fi
else
    echo "APP_DATA=missing"
fi

# Neither root may exist before provisioning; measure the disk each will live
# on instead.
probe="$root"; while [[ ! -e "$probe" && "$probe" != / ]]; do probe="$(dirname "$probe")"; done
echo "DISK_STACK=$(df -h --output=avail "$probe" 2>/dev/null | tail -n1 | tr -d ' ')"
probe="$backup"; while [[ ! -e "$probe" && "$probe" != / ]]; do probe="$(dirname "$probe")"; done
echo "DISK_BACKUP=$(df -h --output=avail "$probe" 2>/dev/null | tail -n1 | tr -d ' ')"
echo "DISK_DOCKER=$(df -h --output=avail "$(docker info --format '{{.DockerRootDir}}' 2>/dev/null || echo /)" 2>/dev/null | tail -n1 | tr -d ' ')"
awk '/^MemTotal:/ {t=$2} /^MemAvailable:/ {a=$2} END {if (t) printf "MEM=%d MiB free of %d MiB\n", a/1024, t/1024}' /proc/meminfo

echo "CONTAINERS<<"
docker ps -a --filter "label=com.docker.compose.project=$project" \
    --format '{{.Names}}\t{{.Status}}' 2>/dev/null
echo ">>"
REMOTE
)"
    [[ -n "$REMOTE_STATE" ]] || REMOTE_STATE="REACHABLE=no"
}

remote_state_reset() { REMOTE_FETCHED=false; REMOTE_STATE=''; }

# rs <key> — one value, control characters stripped so a hostile value cannot
# drive the terminal.
rs() {
    printf '%s\n' "$REMOTE_STATE" | sed -n "s/^$1=//p" | head -n1 \
        | LC_ALL=C tr -d '\000-\010\013-\037\177'
}

rs_containers() {
    printf '%s\n' "$REMOTE_STATE" | sed -n '/^CONTAINERS<</,/^>>/p' | sed '1d;$d'
}

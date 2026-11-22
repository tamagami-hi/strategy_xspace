#!/usr/bin/env bash
# Runs on beonedge: ssh beonedge 'bash -s <label> <runs> [ENV=VALUE ...]' < measure.sh
set -u
label=$1; runs=$2; shift 2
image=ssp-worker:0.1.1-dev.852.g3bb63259c
data=/srv/dev_stack/STRATEGY_SPACE/data
user_dir=users/01a20353-4e07-7487-8680-35014a23b3d7
base=$user_dir/runs/01a2035a-3fed-76e6-b344-04732ceab90e/analysis/base
snippet='
import json, os, sys
def status():
    wanted = ("VmPeak", "VmHWM", "Threads")
    lines = (line.split(":", 1) for line in open("/proc/self/status"))
    return " ".join(f"{k}={v.strip()}" for k, v in lines if k in wanted)
os.chdir(sys.argv[1])
import ssp_worker.child as child
code = child.main([sys.argv[1]])
report = json.load(open(sys.argv[1] + "/report.json"))
print("exit=%d report=%s failed=%s %s" % (code, report["status"], report["failed"], status()))
'
for i in $(seq 1 "$runs"); do
  now=$(TZ=Asia/Kolkata date +%H%M)
  if [ "$now" -ge 0915 ] && [ "$now" -lt 1530 ]; then
    echo "$label $i skipped: the market session (IST $now)"; continue
  fi
  available=$(free -m | awk '/^Mem:/ {print $7}')
  if [ "$available" -lt 4096 ]; then
    echo "$label $i skipped: ${available} MiB available"; continue
  fi
  started=$(date +%s.%N)
  line=$(docker run --rm --name ssp-d4-measure --network none --read-only \
      --user 10001:10001 --memory 1g --memory-swap 1g --cpus 1 \
      -v "$data/$base/job.json:/ro/job.json:ro" \
      -v "$data/$base/view:/ro/view:ro" \
      -v "$data/market/daily/NIFTY.parquet:/ro/NIFTY.parquet:ro" \
      --tmpfs /app/data:size=64m,uid=10001,gid=10001,mode=0700 --tmpfs /tmp:size=16m \
      --entrypoint sh "$image" -c '
        job=/app/data/$1; shift
        mkdir -p "$job" /app/data/market/daily || exit 9
        cp /ro/job.json "$job/" && cp -r /ro/view "$job/" \
          && cp /ro/NIFTY.parquet /app/data/market/daily/ || exit 9
        exec env -i PATH=/opt/venv/bin:/usr/bin:/bin HOME="$job" PYTHONHASHSEED=0 \
          OMP_NUM_THREADS=1 OPENBLAS_NUM_THREADS=1 MKL_NUM_THREADS=1 SSP_JOB_DIR="$job" "$@" \
          /opt/venv/bin/python -I -c "$0" "$job"' "$snippet" "$base" "$@" 2>/dev/null)
  code=$?
  printf '%s %2d available=%sMiB container_exit=%d %.1fs %s\n' "$label" "$i" "$available" "$code" \
    "$(echo "$(date +%s.%N) - $started" | bc)" "${line:-no report}"
done

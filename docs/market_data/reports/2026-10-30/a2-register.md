# A2's registration check on beonedge, 2026-10-30

**Written on 2026-10-30 at 23:05 IST, from a run between 22:48:39 and 22:50:57 IST, after the close, with tickvault idle.** Every archived index chain day was registered by `ssp-app check register` at commit `d2af1ff`, into a new registry on a tmpfs inside the throwaway container `ssp-check-a2` on `beonedge`, as uid 10001, with the archive mounted read-only and no network. Nothing was written to the archive or to the host's disk. Never rewritten; a later check gets its own file.

## When, and whether tickvault was idle

Friday 2026-10-30 is a trading day. Its six index chain files reached the archive between 15:42:24 and 15:43:57 IST (`ls -l`): BANKEX 847,466 bytes, BANKNIFTY 22,921,928, FINNIFTY 3,299,715, MIDCPNIFTY 7,731,859, NIFTY 25,436,680 and SENSEX 36,669,108. The idle rule is A1's: no raw `*.bin` file written in the last 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS`, and, on a weekday after 08:30 IST, all six of the day's chain files archived. Checked four times, read-only over `ssh -o BatchMode=yes beonedge`:

| Check | IST | Raw files written in the last 5 min | Today's chain files archived |
| --- | --- | --- | --- |
| at the start, before the build | 22:38 | 0 | 6 |
| before shipping the image | 22:47 | 0 | 6 |
| before the run | 22:48 | 0 | 6 |
| right after the run | 22:50 | 0 | 6 |

Each check ran:

```bash
read TODAY HM DOW <<<"$(TZ=Asia/Kolkata date '+%F %H%M %u')"
ACTIVE=$(ssh -o BatchMode=yes beonedge "find /srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA/INDICES /srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA/INDICES_FnO /srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA/STOCKS -name '*.bin' -mmin -5 2>/dev/null | wc -l")
ARCHIVED=$(ssh -o BatchMode=yes beonedge "ls /srv/data/DATA_DOWNLOADER/ARCHIVE/INDICES/*/$TODAY.bin.zst 2>/dev/null | wc -l")
```

tickvault counts as idle when `ACTIVE` is 0 and the day is a Saturday or Sunday (`DOW` 6 or 7), or the time is before 08:30, or `ARCHIVED` is 6.

## The machine and the container

- **`beonedge`:** x86_64, kernel 7.0.0-38-generic, 8 cores, 14 GiB of memory with 11 GiB available (`uname -mr`, `nproc`, `free -g`). The archive's `INDICES/` held 392 files in 5.7 G (`du -sh`): BANKEX 57, BANKNIFTY 69, FINNIFTY 70, MIDCPNIFTY 57, NIFTY 70 and SENSEX 69, each ending at `2026-10-30.bin.zst`. They make 390 source-days, since NIFTY's and FINNIFTY's 2026-08-31 each have a `.p2` segment.
- **cgroup v2:** `stat -fc %T /sys/fs/cgroup` printed `cgroup2fs`, `cgroup.controllers` listed `cpuset cpu io memory hugetlb pids rdma misc dmem`, and kernel 7.0 has `memory.peak` (it needs 5.19 or later). Docker uses the systemd cgroup driver: the container's cgroup was `/sys/fs/cgroup/system.slice/docker-<id>.scope`, with `memory.max` 1342177280.
- **The container** had ssp-app's planned share (architecture §6), `--cpus 1.5 --memory 1280m`. `check register` runs on the main thread, and nothing in its path starts a runtime or a thread, so it used one core at most.

## The image

`ssp-app:a2-d2af1ff`, built on `falcon` (22 cores, 15 GiB, Docker 28.5.2) from `docker/app.Dockerfile` in a detached worktree of `d2af1ff` (`git worktree add --detach <copy> d2af1ff`, with an empty `git status`), which was removed after the run. The build passed no build argument, so cargo ran with the Dockerfile's own `CARGO_BUILD_JOBS=8`, and docker set no memory cap.

| | |
| --- | --- |
| build | 149.1 s wall from a cold cache (no BuildKit cache; the three base images pulled); the cargo build step took 80.2 s of it |
| size | 95.6 MB on `falcon`; 206 MB in `beonedge`'s `docker image ls` |
| load | `docker save ssp-app:a2-d2af1ff \| ssh -o BatchMode=yes beonedge docker load`: 88.7 s, both exit codes 0 |

**The code since `d2af1ff`:** at `63a9f2d`, `git log --oneline d2af1ff..main -- 'crates/ssp-core/src/registry/**' 'crates/ssp-core/src/archive/**' 'crates/ssp-app/src/check*'` prints nothing, and `git diff --stat d2af1ff main -- crates` is empty. The commits after `d2af1ff` changed only tests (the integration pass's `4b638bb`, `913bbd3` and `d343946`), `.dockerignore` (`e2eb4ad`) and documents.

**Rehearsed on `falcon` first,** over the copy's `tests/fixtures/archive`:

```bash
docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --tmpfs /registry:rw,size=16m,mode=1777 \
  --cap-drop ALL --security-opt no-new-privileges:true -v <copy>/tests/fixtures/archive:/data/archive:ro \
  ssp-app:a2-d2af1ff check register --archive /data/archive --registry /registry
```

It exited 0. It registered 5 source-days on 4 dates and 245 keys, in a 28,516-byte log, the size of `tests/fixtures/registry/registry.v1.log`, and the rebuild reproduced it. With `archive`, `registry`, `timing`, `peak_rss_kib`, `log.file`, `log.created_unix_ms` and `rebuild.ms` deleted by jq, its report equalled the report of `cargo run --release -q -p ssp-app -- check register --archive tests/fixtures/archive --registry <a new empty folder>` run in the same copy (`diff` printed nothing). `peak_rss_kib` was 5,772 in the image and 5,852 from cargo.

## The commands

All of them ran from `falcon`. The tracks' `beonedge` lock (`flock`) was held from 22:47:03 to 22:51:00 IST, through the load, the run and the removal, so no other `ssp-check-*` container ran meanwhile.

**The cgroup check:**

```bash
ssh -o BatchMode=yes beonedge 'stat -fc %T /sys/fs/cgroup; cat /sys/fs/cgroup/cgroup.controllers; uname -r'
```

**The run**, as `ssh -o BatchMode=yes beonedge "<command>"`, with its stdout and stderr saved on `falcon` and `date +%s.%N` taken around the ssh:

```bash
docker run --rm --pull never --name ssp-check-a2 --user 10001:10001 --network none --read-only --tmpfs /tmp \
  --tmpfs /registry:rw,size=64m,mode=1777 --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro ssp-app:a2-d2af1ff check register --archive /data/archive --registry /registry
```

**The poller**, a second ssh session started 2 s before the run. A `--rm` container's cgroup goes when it exits, so the poller read it every 0.5 s while it lived. `memory.peak` is a high-water mark, so its last sample is the peak up to that moment. The poller's only docker command is `docker inspect` of `ssp-check-a2`, and it reads nothing but `/sys/fs/cgroup`:

```bash
ssh -o BatchMode=yes beonedge 'bash -s' > memory.poll 2>&1 <<'EOS' &
for i in $(seq 1 600); do id=$(docker inspect --format '{{.Id}}' ssp-check-a2 2>/dev/null) && [ -n "$id" ] && break; sleep 0.1; done
cg=""
for j in $(seq 1 100); do
  for c in "/sys/fs/cgroup/system.slice/docker-$id.scope" "/sys/fs/cgroup/docker/$id"; do [ -d "$c" ] && cg=$c && break 2; done
  sleep 0.1
done
echo "id=$id cgroup=$cg memory.max=$(cat "$cg/memory.max" 2>/dev/null)"
while [ -n "$cg" ] && [ -d "$cg" ]; do
  echo "t=$(date +%s.%N) peak=$(cat "$cg/memory.peak" 2>/dev/null) current=$(cat "$cg/memory.current" 2>/dev/null) $(grep -E '^(anon|file|shmem|kernel|sock) ' "$cg/memory.stat" 2>/dev/null | tr '\n' ' ')"
  sleep 0.5
done
echo "gone t=$(date +%s.%N)"
EOS
```

**The cleanup** on `beonedge`, then its check:

```bash
ssh -o BatchMode=yes beonedge "docker image rm ssp-app:a2-d2af1ff"
ssh -o BatchMode=yes beonedge 'bash -s' <<'EOS'
echo "# docker ps -a --filter name=ssp-check-a2"; docker ps -a --filter name=ssp-check-a2 --format '{{.Names}}'
echo "# docker ps -a --filter name=ssp-check-"; docker ps -a --filter name=ssp-check- --format '{{.Names}}'
echo "# docker image ls --filter reference=ssp-*"; docker image ls --filter 'reference=ssp-*' --format '{{.Repository}}:{{.Tag}}'
echo "# docker ps --filter name=ssp-placeholder"; docker ps --filter name=ssp-placeholder --format '{{.Names}} {{.Status}}'
EOS
```

On `falcon`: `docker image rm ssp-app:a2-d2af1ff`, then `docker image ls --filter 'reference=ssp-*'` and `docker ps -a --filter name=ssp-check-`, then `git worktree remove <copy>`.

## What was found

**Every archived index chain day registers, and the rebuild reproduces the registry.** `check register` exited 0 after 137.6 s. Its summary line:

```
check register: 390 source-days on 69 dates registered (0 already, 0 refused), 10863 new keys, 10863 ids, 1581892 bytes; rebuild reproduced over 390 source-days; peak RSS 22516 KiB; 136324 ms
```

- **Registered:** 390 source-days on 69 dates, 2026-07-23 to 2026-10-30. They are A1's 384 source-days on 68 dates through 2026-10-29, and 2026-10-30's six. None was already registered, refused or ignored: `refused` and `ignored` are empty.
- **Ids:** 10,863, dense from 1 (the reader refuses a gap or a repeat).
- **The registry:** `registry.v1.log`, 1,581,892 bytes: 10,863 key records, 390 day records and no attribute record. 0 bytes were truncated.

### The ids per underlying and kind

The report's `ids.groups`, in its order. Each group's first and last key are the keys of its lowest and highest id.

| Underlying | Kind | Ids | First id | Last id | First key | Last key | First day | Last day |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| BANKEX | `index_option` | 908 | 2413 | 10629 | `OPT:BFO:BANKEX:2026-08-27:6040000:CE` | `OPT:BFO:BANKEX:2026-11-26:6670000:PE` | 2026-08-10 | 2026-10-30 |
| BANKEX | `index_spot` | 1 | 2412 | 2412 | `IDX:BSE:BANKEX` | `IDX:BSE:BANKEX` | 2026-08-10 | 2026-10-30 |
| BANKNIFTY | `index_option` | 1,176 | 3 | 10643 | `OPT:NFO:BANKNIFTY:2026-07-28:5180000:CE` | `OPT:NFO:BANKNIFTY:2026-11-23:5990000:PE` | 2026-07-23 | 2026-10-30 |
| BANKNIFTY | `index_spot` | 1 | 1 | 1 | `IDX:NSE:BANKNIFTY` | `IDX:NSE:BANKNIFTY` | 2026-07-23 | 2026-10-30 |
| FINNIFTY | `index_option` | 1,162 | 206 | 10657 | `OPT:NFO:FINNIFTY:2026-07-28:2355000:CE` | `OPT:NFO:FINNIFTY:2026-11-23:2840000:PE` | 2026-07-23 | 2026-10-30 |
| FINNIFTY | `index_spot` | 1 | 205 | 205 | `IDX:NSE:FINNIFTY` | `IDX:NSE:FINNIFTY` | 2026-07-23 | 2026-10-30 |
| INDIAVIX | `india_vix` | 1 | 2 | 2 | `IDX:NSE:INDIAVIX` | `IDX:NSE:INDIAVIX` | 2026-07-23 | 2026-10-30 |
| MIDCPNIFTY | `index_option` | 998 | 2630 | 10661 | `OPT:NFO:MIDCPNIFTY:2026-08-25:1365000:CE` | `OPT:NFO:MIDCPNIFTY:2026-11-23:1460000:PE` | 2026-08-10 | 2026-10-30 |
| MIDCPNIFTY | `index_spot` | 1 | 2629 | 2629 | `IDX:NSE:MIDCPNIFTY` | `IDX:NSE:MIDCPNIFTY` | 2026-08-10 | 2026-10-30 |
| NIFTY | `index_option` | 3,056 | 409 | 10405 | `OPT:NFO:NIFTY:2026-07-28:2140000:CE` | `OPT:NFO:NIFTY:2026-11-03:2520000:PE` | 2026-07-23 | 2026-10-30 |
| NIFTY | `index_spot` | 1 | 408 | 408 | `IDX:NSE:NIFTY` | `IDX:NSE:NIFTY` | 2026-07-23 | 2026-10-30 |
| SENSEX | `index_option` | 3,556 | 608 | 10863 | `OPT:BFO:SENSEX:2026-07-23:7150000:CE` | `OPT:BFO:SENSEX:2026-11-05:7920000:PE` | 2026-07-23 | 2026-10-30 |
| SENSEX | `index_spot` | 1 | 607 | 607 | `IDX:BSE:SENSEX` | `IDX:BSE:SENSEX` | 2026-07-23 | 2026-10-30 |
| **all** | | **10,863** | 1 | 10863 | | | 2026-07-23 | 2026-10-30 |

- **Row 29's spelling holds on the real data** (the market data library's SID-3): the exchange for a spot and for India VIX (`IDX:NSE:…`, `IDX:BSE:…`), the derivatives segment for an option (`OPT:NFO:…` for NSE's four indices, `OPT:BFO:…` for BANKEX and SENSEX), the header's expiry verbatim and the strike in paise.
- **The ids follow archive order** (security-id-plan §3). `IDX:NSE:BANKNIFTY` is id 1, because BANKNIFTY comes first by name on the first date, 2026-07-23, when BANKEX has no day yet. `IDX:NSE:INDIAVIX` is id 2, after that day's spot and before its strikes. FINNIFTY's spot is 205, NIFTY's 408 and SENSEX's 607, all first seen on 2026-07-23. BANKEX's (2412) and MIDCPNIFTY's (2629) arrive with their first day, 2026-08-10.

### The wall time

| | ms |
| --- | --- |
| `timing.register_ms` | 68,155.6 |
| `timing.rebuild_ms` | 68,161.8 |
| `timing.wall_ms` | 136,324.4 |
| the ssh, timed on `falcon` | 137,575 |

- **Per date:** 68,155.6 ms over 69 dates is 987.8 ms a date on average, or 174.8 ms a source-day; the report gives no time per date. replay-store-plan §4's target for one archived day's `registry_check`, every source, with its market row, is under 10 s on one capped core. This run used one core under a 1.5-core cap, and A3's market row is not in it.
- **The rebuild check** re-reads the archive, and took as long as the registration.

### The container's peak memory

| Measure | Bytes | MiB |
| --- | --- | --- |
| `memory.peak`, last sample, 0.53 s before the cgroup went | 1,342,177,280 | 1280.0 |
| `memory.max` | 1,342,177,280 | 1280.0 |
| highest `file` sampled | 1,328,205,824 | 1266.7 |
| highest `anon` sampled | 18,128,896 | 17.3 |
| highest `shmem` sampled | 1,585,152 | 1.5 |
| highest `kernel` sampled | 3,768,320 | 3.6 |
| `VmHWM` (`peak_rss_kib`, 22,516 KiB) | 23,056,384 | 22.0 |

- **What `memory.peak` includes:** it is the high-water mark of the cgroup's `memory.current`, which counts everything charged to the container. That is the process's anonymous memory; the page cache of the archive files it read through the read-only mount; the pages of its tmpfs mounts (`shmem`: the registry's 1,581,892-byte log in 387 pages of 4 KiB); and kernel memory (slab, stacks, page tables). It reached the cap 15.0 s into the run and stayed there for the remaining samples (264 in all). Page cache can be reclaimed, so at the cap the kernel reclaimed it; the process was not killed and exited 0.
- **What the process used:** `VmHWM` is the process's own resident high-water mark: its anonymous memory and the mapped pages of its binary, without the page cache of the files it reads. It was 22.0 MiB, and `anon` peaked at 17.3 MiB. So registering the whole archive needs about 22 MiB. `memory.peak` at the cap measures the page cache, not the process.

### The rebuild check

`rebuild.reproduced` is `true`, over 390 source-days and 10,863 keys, with `difference` null, in 68,161.8 ms. Re-deriving every batch from the archive gave exactly the log that the registration wrote (security-id-plan §3).

## The cleanup

- **On `beonedge`:** `docker image rm ssp-app:a2-d2af1ff` untagged and deleted the image. Afterwards `docker ps -a --filter name=ssp-check-a2`, `docker ps -a --filter name=ssp-check-` and `docker image ls --filter 'reference=ssp-*'` printed nothing, and `ssp-placeholder` was untouched (up 31 hours).
- **On `falcon`:** the image was removed, `docker image ls --filter 'reference=ssp-*'` and `docker ps -a --filter name=ssp-check-` printed nothing, and the detached worktree was removed.

## What it means

- No source-day was refused, nothing was ignored and the rebuild found no difference, so there is no finding and no question row. The next row stays 32.
- The evidence stands for `main`'s registry and archive code: no commit after `d2af1ff` changed it (above).

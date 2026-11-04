# B2's store on beonedge, 2026-11-04

**Written by the `data` track on 2026-11-04 at 23:15 IST, from runs between 17:53 and 23:06 IST on a trading day, after the close, with tickvault idle.** Replay-store-plan §4's targets and §5's choices, measured with `ssp-app check store` and `ssp-app check register`. Never rewritten; a later measure gets a report of its own. Every number is warm: nothing here can drop the page cache without `sudo`, so a read after a restart is not measured.

## When, and whether tickvault was idle

Today's file was in the archive for all six indices, `INDICES_FnO` and `STOCKS` before the first run: `STOCKS/2026-11-04.bin.zst` was written at 15:49:27 and `INDICES/NIFTY/2026-11-04.bin.zst` at 15:43:39. Each check, read-only over `ssh -o BatchMode=yes beonedge`, counted the raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find -mmin -5`) and read each folder's last day file in the archive.

| Check | IST | Raw files written in the last 5 min | Last day archived, every folder |
| --- | --- | --- | --- |
| first look | 17:53:49 | 0 | 2026-11-04 |
| before shipping the images at `c1e538d` | 18:57:43 | 0 | 2026-11-04 |
| before the registration | 18:57:50 | 0 | 2026-11-04 |
| before today's registration | 19:15:32 | 0 | 2026-11-04 |
| before each `check store`, five | 19:21:17 to 19:36:59 | 0 | 2026-11-04 |
| before the second `check register` | 19:39:53 | 0 | 2026-11-04 |
| before each `ssp-feed check`, twelve | 19:46:53 to 19:49:03 | 0 | 2026-11-04 |
| before shipping the image of the chosen encoding | 20:04:16 | 0 | 2026-11-04 |
| before the chosen encoding, each of three attempts | 20:04:22, 22:55:11, 23:03:25 | 0 | 2026-11-04 |
| before and after the removal | 23:06:31, 23:06:37 | 0 | 2026-11-04 |

## The machine and the containers

- `beonedge`: Intel Core i7-7700 at 3.60 GHz, 8 cores, 14 GiB of memory, 10 GiB available, no SHA extensions (`/proc/cpuinfo`, `nproc`, `free -g` over ssh). The archive is on `/dev/sdc1`, the store on `/dev/sdd1`, both 1.8 TB.
- Every container ran `--rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true`, one at a time, named `ssp-check-b2`, with the archive at `/data/archive:ro` and `/srv/backup/market_data_cache`, empty and owned by uid 10001, at `/data/store`. Everything written went to `/data/store/check-b2/`, which a last container removed. The registration of the earlier days had `--cpus 1.5 --memory 1280m`; every run measured against "one capped core" had `--cpus 1 --memory 1280m`.
- Tally's `beonedge` lock was held from 18:00 to 23:06. `.temp/tracks/beonedge.lock` was held by `flock` over every run and the removal, 18:00 until its holder stopped while the build was paused, and again for each later attempt; nothing was running on `beonedge` while it was free.
- The admin rows file is B3's, the seeds of `migrations/0002_seed_costs.sql` (sha256 `4e259e77…`): every row unverified, and no risk-free rate.

## The images

| Image | From | Size (`falcon`) |
| --- | --- | --- |
| `ssp-app:b2-c1e538d` | `docker/app.Dockerfile` at `c1e538d`: the five encodings and both registrations | 129 MB |
| `ssp-app:b2-c1e538d-encoding` | the same with the two source files of `80ed097` (`ENCODING` fixed, `crossing_replayed_ms` added), built before that commit reached `main`: the chosen encoding, measured once more | 129 MB |

`docker save <images> | ssh -o BatchMode=yes beonedge docker load` took 6.3 s. A first attempt at `6bb2e05` was stopped by hand: see below. The last measure ran three times: at 20:04 this build's own 175 s timeout cut its ssh and lost the report, at 22:55 `falcon`'s memory guard killed the session that held it, and at 23:03 it finished. Each left its cache behind and each attempt took a fresh one.

## What the first attempt found

At `6bb2e05` the earlier days' registration took about 1,600 s, against B3's 212.5 s, and the rebuild as long. Scans ran near 400 MB/s, where they had run at 3 GB/s: since `7d2cd43` every scan hashed its decompressed bytes with SHA-256, for a comparison only a day's two reads need, and this CPU has no SHA extensions. `c1e538d` moved the scan's fingerprint to CRC-32C and left the store's provenance on SHA-256. That run was stopped, what it wrote removed and its images removed, and everything below is at `c1e538d` or later. Registering the same 71 dates then took 327.2 s.

## The commands

The earlier days were registered from a view of symlinks in the container's `/tmp`, every `*.bin.zst` of the archive but 2026-11-04's, so that today could be registered alone afterwards:

```bash
ssh -o BatchMode=yes beonedge "docker run <flags> -i --name ssp-check-b2 --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v /srv/backup/market_data_cache:/data/store --entrypoint /bin/sh ssp-app:b2-c1e538d -c '<make the view> ; exec ssp-app check register --archive /tmp/view --registry /data/store/check-b2/registry --admin /tmp/admin-rows.json --data /data/store/check-b2/data'" < admin-rows.json
ssh -n -o BatchMode=yes beonedge "docker run <flags> --name ssp-check-b2 --cpus 1 --memory 1280m <the two mounts> ssp-app:b2-c1e538d check register --archive /data/archive --registry /data/store/check-b2/registry --admin /data/store/check-b2/admin-rows.json --data /data/store/check-b2/data"
ssh -n -o BatchMode=yes beonedge "docker run <flags> --name ssp-check-b2 --cpus 1 --memory 1280m <the two mounts> --entrypoint /bin/sh ssp-app:b2-c1e538d -c 'mkdir -p /data/store/check-b2/cache-<encoding> && exec ssp-app check store --archive /data/archive --registry /data/store/check-b2/registry --cache /data/store/check-b2/cache-<encoding> --underlying NIFTY --from 2026-11-03 --to 2026-11-04 --capacity <1024|3600> --codec <lz4|zstd1> --orientation <security|second> --limit-mib 64'"
```

A second `check register` with nothing new to register gave the same run's fixed costs, so that the day's market rows could be told from them. Afterwards `rm -rf /data/store/check-b2` from a container (8.2 GB; the folder is empty again), `docker image rm` of all three images on `beonedge` and on `falcon`, and `docker ps -a --filter name=ssp-check` and `docker image ls --filter 'reference=ssp-*'` printed nothing. `ssp-placeholder` was untouched (up 6 days). The raw reports are in [b2-b10-evidence/](b2-b10-evidence/), the registrations without their ids and catalogue.

## The registration

71 dates, 532 source-days, 12,719 ids, nothing refused, and the rebuild reproduced them (registration 327.2 s, rebuild 322.4 s, market rows and catalogue 410.0 s, `VmHWM` 73.1 MiB). Then 2026-11-04 alone, on one capped core: 8 source-days, 256 new ids, in 5,178 ms. A log of 2,357,247 bytes holds 12,975 ids, the rebuild reproduced them over 540 source-days in 326.7 s, and `IDX:NSE:NIFTY` is still 408.

That run's report leaves 12,087 ms outside the registration and the rebuild, with six market rows written; the same run with nothing to write leaves 5,217 ms. So the day's six market rows took 6,870 ms, and the day 12.05 s.

## The encodings

Every source of 2026-11-03 and 2026-11-04, then the reads, over NIFTY's first day. One day's sources are six index chains (188 to 204 ids, 23,080 and 23,089 seconds), `INDICES_FnO` (24 ids) and `STOCKS` (867 ids). STOCKS is 2026-11-03's; GB is each day's files; `check store` holds to `--limit-mib 64`.

| Block | Codec | Orientation | STOCKS s | GB 11-03 | GB 11-04 | seek mean ms | seek max ms | one security ms | stored open ms | walk ms | archive open ms | crossing ms | `VmHWM` MiB |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1,024 | LZ4 | security | 56.6 | 0.69 | 0.71 | 1.92 | 24.61 | 34.3 | 468.8 | 3.80 | 628.8 | 308.6 | 91.4 |
| 1,024 | zstd 1 | security | 55.0 | 0.34 | 0.36 | 1.40 | 3.89 | 27.8 | 267.3 | 3.68 | 622.7 | 290.6 | 91.2 |
| 1,024 | LZ4 | second | 60.2 | 1.21 | 1.23 | 1.99 | 27.36 | 23.0 | 355.9 | 3.74 | 682.0 | 269.1 | 91.8 |
| 1,024 | zstd 1 | second | 53.7 | 0.37 | 0.39 | 1.13 | 1.93 | 27.5 | 261.7 | 3.76 | 667.7 | 308.0 | 91.6 |
| 3,600 | LZ4 | security | 136.6 | 0.68 | 0.70 | 6.19 | 50.47 | 34.9 | 353.4 | 3.79 | 696.5 | 323.6 | 100.2 |

3,600 with zstd was not run: its STOCKS time comes from how few fields fit a pass, which the codec does not change, and 3,600 with LZ4 already passed the job's 96 MiB. One run each, so differences of a few percent mean nothing.

**The choice, [replay-store-plan](../../next/replay-store-plan.md) §5: 1,024 s, zstd level 1, security-major,** fixed in `ENCODING` by `80ed097`. zstd stored half LZ4's bytes at no cost in build time; on the synthetic day used while building, LZ4 had looked far quicker to build, and that did not hold on real days.

## The targets, at the chosen encoding

From the last run, at `ssp-app:b2-c1e538d-encoding`, `--cpus 1`, reads warm, and the registration above.

| Operation | Target | Measured | Where it comes from | Met |
| --- | --- | --- | --- | --- |
| seek to any second of a stored day | under 50 ms | 1.26 ms mean, 1.69 ms worst of 64 | `seek_mean_ms`, `seek_max_ms` | yes |
| replay a stored index day, 20 securities | under 0.5 s | 0.289 s (285.4 ms to open, 3.9 ms to walk) | `stored_open_ms`, `stored_walk_ms`: NIFTY 2026-11-03, 23,080 s, `ltp`, `bid`, `ask`, ten strikes a side | yes |
| `registry_check` of one archived day | under 10 s on one capped core | 12.05 s | `register_ms` and the market rows, below | **no** |
| first replay of an index day not yet stored | under 1 s | 0.641 s | `archive_open_ms` | yes |
| cross from one stored day to the next during a replay | under 100 ms | 14.2 ms | `crossing_replayed_ms`; `crossing_ms`, reached 4 ms after the day began, is 310.8 ms | yes, at a replay's pace |
| transcode one STOCKS day on one capped core | under 30 s | 55.6 s and 55.7 s | `sources[STOCKS].seconds` | **no** |

The days stored in 0.337 and 0.356 GB, so the 72 dates archived would take about 25 GB. A transcode's `VmHWM` was 91.0 MiB of the job's 96 MiB; the run's own, with a day open and the next prefetched, ended at 128.8 MiB. No `check store` ran during a session.

**Crossing.** `crossing_ms` joins the next day's prefetch 4 ms after a no-op walk began, so it is that day's whole open, which only a strategy that finishes a day in 4 ms would meet. `80ed097` added `crossing_replayed_ms`, the first day held for 2 s.

**STOCKS.** A field's block of 867 ids by 1,024 seconds is 7.2 MB raw, so about eight of the 41 fields fit a pass within 64 MiB, and each of six passes decompresses the day's 5.8 GB (the [survey](../2026-10-28/archive-survey.md)'s size) again. The provenance's read hashes those bytes with SHA-256 once more, about 15 s at the rate above: an estimate, not a measure. It is one build a day, after the close, within 91.2 MiB. The target is missed by 25 s, and nothing here closes it.

**`registry_check`.** 5.18 s of registration and 6.87 s of market rows for six indices: 12.05 s against 10.

## What stays open

- Two targets are missed: a STOCKS transcode at 55.6 s against 30, and `registry_check` at 12.05 s against 10. They were proposals, and these are their measures; whether to work on them or move them is not settled here.
- Reads after a restart are unmeasured: dropping the page cache needs `sudo`.
- `check store` reads NIFTY alone, once per encoding. The last run repeats the chosen encoding, and its reads came within 11% of the first run's, but for the seek's worst (1.69 ms against 3.89).

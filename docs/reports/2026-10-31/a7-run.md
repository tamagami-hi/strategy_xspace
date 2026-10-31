# A7's `check run` on beonedge: Stage A's gate evidence, 2026-10-31

**Written by the `product` track's A7 close on 2026-10-31, from runs between 11:06 and 11:16 IST on a Saturday, with tickvault idle.** `ssp-app check register` registered the whole archive from an empty registry, and `ssp-app check run` then ran example A over every archived NIFTY day from 2026-07-23 to 2026-10-30 (build-order A7's Evidence). Both ran in one throwaway container on `beonedge`, from the image built at `efa76ea`, as uid 10001, with the archive mounted read-only and no network. The registry and the run's files were written to the container's tmpfs and came back as a tar on stdout. Nothing was written to the archive. Never rewritten; a later check gets a report of its own.

The run's report, as `check run` printed it, is [a7-run.json](a7-run.json) (sha256 `e257d346…a4b102`).

## When, and whether tickvault was idle

Saturday 2026-10-31 is no trading day (PRJ-6). Each check, read-only over `ssh -o BatchMode=yes beonedge`, counted the raw `*.bin` files written in the previous 5 minutes under tickvault's live `MARKET_DATA/INDICES`, `INDICES_FnO` and `STOCKS` (`find -mmin -5`) and read the last day file in the archive's `INDICES/NIFTY/`:

| Check | IST | Raw files written in the last 5 min | Last NIFTY day archived |
| --- | --- | --- | --- |
| before shipping the image | 11:06:41 | 0 | 2026-10-30 |
| before the run | 11:08:53 | 0 | 2026-10-30 |
| after the run | 11:16:40 | 0 | 2026-10-30 |

The tracks' shared `beonedge` lock on `falcon` was held (`flock`) from the first check to the image's removal, so no other track's container ran meanwhile. Before the first check, `beonedge` held no `ssp-check-*` container and no `ssp-*` image.

## The machine, the image and the container

- **`beonedge`:** x86_64, kernel 7.0.0-38-generic, 8 cores, 14 GiB of memory with 11 GiB available (`uname -mr`, `nproc`, `free -g`). Its archive's `INDICES/NIFTY/` held 70 files on 69 dates, 2026-07-23 to 2026-10-30.
- **The image:** `ssp-app:a7-efa76ea`, from `docker/app.Dockerfile` at `efa76ea`, 117 MB, built on `falcon` in 49.7 s. `docker save … | ssh beonedge docker load` took 132.0 s.
  - `git log efa76ea..19a7c3b -- crates Cargo.toml Cargo.lock rust-toolchain.toml migrations docker .dockerignore` lists only `19a7c3b`, which changes the builder job's done summary (`jobs/builder.rs`, `jobs/charged.rs`). `check run` and `check register` call neither file, so these numbers stand for `main`'s code at `19a7c3b`.
  - Rehearsed on `falcon` over `tests/fixtures/examples` (2026-10-19 to 2026-10-28), the image's two reports equalled the debug binary's but for paths, times and `peak_rss_kib`, and the run's files were byte-identical. That rehearsal ran 7 days, 6 traded, with net P&L −346,903 paise in the base view and −823,952 under the adjustment below, its largest day 11,424 bytes and `VmHWM` 19,068 KiB.
- **The container:** `--rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m`, with the archive at `/data/archive:ro`. It ran for 465.6 s, ssh included.
- **Afterwards:** `docker image rm ssp-app:a7-efa76ea` on `beonedge` and on `falcon`. On `beonedge`, `docker ps -a --filter name=ssp-check-` and `docker image ls --filter 'reference=ssp-*'` printed nothing, and `ssp-placeholder` was untouched (up 43 hours).

## The inputs

| File | What it is | sha256 |
| --- | --- | --- |
| `example-a.json` | example A, equal to `EXAMPLE_A` in `tests/unit/core/spec/support.rs`: the ATM call and put sold at 09:20:00, 25% leg stop-losses (its parameter `sl_pct`), one re-entry at cost, no re-entry after 14:30:00, the overall MTM stop of ₹6,000, the exit at 15:15:00, DTE 0 to 6 as its filter, slippage 0.5% | `f461b408…72617a` |
| `admin-rows.json` | the seeds: `migrations/0001_init.sql` and `0002_seed_costs.sql` at `62fe449`, migrated into a throwaway database on `ssp-test-postgres` and dumped by the manual's query, the database dropped at once. 9 `market_sessions`, 22 `lot_sizes`, 75 `charge_rates` and no `risk_free_rates` row, every one unverified, 37,933 bytes. No migration has changed since `62fe449`. | `4e259e77…04f55c` |
| `adjustment.json` | the adjustment, as `run_adjustments.settings` stores it: `{"slippage_pct_ppb": 2500000, "slippage_scope": "every_fill", "vix": {"op": "above", "value_x100": 1500, "at": "entry", "origin": null}, "dte": [0, 1, 2, 3, 4, 5, 6], "weekdays": null, "excluded_dates": null, "regimes": null}`, that is 0.25% on every fill, VIX above 15.00 at the entry, DTE 0 to 6 | `129a9fc3…14cdf2` |
| `range.env` | `FROM=2026-07-23`, `TO=2026-10-30` | |

## The commands

On `falcon`, the inputs went in as a tar on the container's stdin, and its outputs came back the same way:

```bash
tar -cf - -C in . | ssh -o BatchMode=yes beonedge "docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true -i --name ssp-check-a7 --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro --entrypoint /bin/sh ssp-app:a7-efa76ea -c 'mkdir /tmp/in && tar -xf - -C /tmp/in && exec sh /tmp/in/inside.sh'" > out.tar
```

`in/inside.sh` (sha256 `7ad741c2…edd775`):

```sh
#!/bin/sh
. /tmp/in/range.env
mkdir -p /tmp/registry /tmp/out
started=$(date +%s.%N)
ssp-app check register --archive /data/archive --registry /tmp/registry --admin /tmp/in/admin-rows.json > /tmp/register.json 2> /tmp/register.log
echo "exit=$? started=$started ended=$(date +%s.%N)" > /tmp/register.exit
started=$(date +%s.%N)
ssp-app check run --archive /data/archive --registry /tmp/registry --admin /tmp/in/admin-rows.json --strategy /tmp/in/example-a.json --from "$FROM" --to "$TO" --out /tmp/out --adjustment /tmp/in/adjustment.json > /tmp/run.json 2> /tmp/run.log
echo "exit=$? started=$started ended=$(date +%s.%N)" > /tmp/run.exit
cd /tmp && exec tar -cf - register.json register.log register.exit run.json run.log run.exit out
```

This differs from the manual's command ([containers-and-deployment](../../manual/containers-and-deployment.md), "Running a strategy headless") in three ways. It keeps both runners' reports and logs, their exit codes and start and end times, and the run's files. It puts the registry under `/tmp` rather than a tmpfs of its own. And it takes its inputs as a folder.

## What was found

**`check register`** exited 0 in 427.3 s by its stamps (427,284 ms by its own clock: registration 211.4 s, the rebuild check 211.2 s). From an empty registry it registered 516 source-days on 69 dates, with 0 refused and 0 unclassified, and it ignored one dotfile. It assigned 12,614 ids in a log of 2,288,578 bytes (12,614 key, 516 day and 3,522 attribute records, nothing truncated), and the rebuild check reproduced it. `VmHWM` was 35,384 KiB. These are B3's counts ([b3-register](../../market_data/reports/2026-10-31/b3-register.md)).

**`check run`** exited 0 in 36.6 s by its stamps: `wall_ms` 36,567.8, of which the run took 18,590.7 ms, the adjustment 0.089 ms, and opening each run day again to find the largest 17,956.1 ms.

- **Days:** 69 dates in the range. **28 were left out** as `axis_untrusted`, every date from 2026-07-23 to 2026-08-31: schema-1 days, whose strike axis may be wrong (row 28). The 41 days from 2026-09-01 to 2026-10-30 ran: 40 traded, and on 2026-10-19 the entry was missed, with no second captured within 60 s of 09:20:00 (`entry_missed`).
- **The rows used:** session 2; lot size 3 (NIFTY `index_option`, 65, from the expiry 2026-01-06); charges 3, 21, 31, 41, 53 and 54; no brokerage plan. All of them are unverified, as seeded (SIM-4). Both views carry "charges from unverified rates", and every one of the 196 fills has `lot_size_verified` false.

| Paise unless named | Base view (0.5%, DTE 0 to 6) | Adjustment (0.25%, VIX above 15.00 at the entry) |
| --- | --- | --- |
| gross P&L | 4,368,325 | 1,620,125 |
| spread slippage, measured | 189,150 (196 fills) | −5,525 (34 fills) |
| slippage percentage | 708,110 | 79,627 |
| charges | 170,564 | 38,887 |
| **net P&L** | **3,489,651** (₹34,896.51) | **1,501,611** (₹15,016.11) |
| trades | 98 | 17 |
| days traded, of 41 | 40 | 7 (2026-10-22 to 2026-10-30) |
| win rate | 39.80% of 98 | 41.18% of 17 |
| average win and loss | 359,768.70 and −178,665.94 | 575,825.87 and −252,916.34 |
| best day | 493,182 (2026-10-23) | 502,421 (2026-10-23) |
| worst day | −642,675 (2026-10-07) | −235,663 (2026-10-22) |
| maximum drawdown | 717,704: trough 2026-09-07, recovered 2026-09-15, 10 trading days | 235,663: 2026-10-21 to 2026-10-22, recovered 2026-10-23, 2 trading days |

Both views are labelled "excl. brokerage" and "risk limits acted on P&L before the slippage percentage". A7's review recomputed every value of this table from the run's stored fills, days and trades with the seeded rows and [simulator](../../engine/next/simulator.md) §5 and §6's rounding, and each equals the report.

**The memory** ([simulator](../../engine/next/simulator.md) §2, [architecture](../../plans/next/architecture.md) §6):

- **`VmHWM` was 180,540 KiB (176.3 MiB), 45.9% of the 384 MiB a builder job has.** It was read once, at the end, so it covers the run, the adjustment and the pass that opened each day again.
- **The largest open day** was 2026-10-14: 94,064,016 bytes of `DayColumns` (89.7 MiB), 56.1% of the engine's day budget, 167,772,160 bytes (160 MiB).

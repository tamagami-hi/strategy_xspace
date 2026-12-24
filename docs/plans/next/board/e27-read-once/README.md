# E27: read each file once, and reuse work across similar runs

**Status:** written 2026-12-22 by the local session for the cloud agent, from `main` at `1239c9b` (release 1.5.0). `git diff --stat 890d139 HEAD -- crates` is empty, so the engine is the one the audit read. **Built:** T1 to T21 and T28 landed on 2026-12-23 and were measured against 1.5.0 the same day ([the report](../../../../engine/reports/2026-12-23/e27-read-once.md)), and are live as release 1.6.0; T23 landed on 2026-12-24 (`0d7cffdd` to `f7cf85d1`, [its evidence](../../../../engine/reports/2026-12-24/e27-t23-hybrid.md)) and is not live. **Not built:** T22 and T24 to T27, because the re-measure found none worth building now ([its report](../../../../engine/reports/2026-12-24/e27-only-if-measured.md)). The paths and line numbers below are from before the build. **The engine freeze of 2026-12-08 is lifted for E27** (ENG-14, the operator, 2026-12-22), because no task changes what a run computes: each keeps every result byte-identical and proves it. The freeze stays for any other engine change. The local session adds E27 to tally and to the board's order of work.

**Read with:** the cloud agent's [I/O audit](../../../../engine/reports/2026-12-21/io-audit.md) and its [trial-result cache plan](../../trial-result-cache.md), which land on `main` with this plan. Three read-only reviews checked the audit against the code at `1239c9b`. Where this plan and the audit differ, this plan wins (the corrections table below).

| File | Holds |
| --- | --- |
| [per-second.md](per-second.md) | T1, T2, T5, T7 to T10, T24 to T26: the counter, the per-second engine, the archive |
| [candles.md](candles.md) | T6, T11 to T14, T20 to T23: the candle path, the hybrid path, the candle replay |
| [app.md](app.md) | T4, T15 to T19, T27: `check run`, the results routes, the market scan, the feed; the smaller reads |
| [cache.md](cache.md) | caching for similar runs: the replay store (T3), the trial memo, IV and Greeks |

Paths without a crate are under `crates/ssp-core/src/`. `http/`, `jobs/`, `replay/`, `db/`, `check_run*.rs` and the top-level `catalogue.rs` are under `crates/ssp-app/src/`, and `ssp-feed/src/` is `crates/ssp-feed/src/`. Test paths start at `tests/`.

## The goal

The operator, 2026-12-22: "focus on the read optimization and as well as the caching for similar runs ... see where I can actually utilize Rust's ownership and referencing power for the same thing".

**The answer.**
- The same files are decoded again inside one job. The largest repeats are in sweeps. Per-second trials walk the whole range once per wave: a 4-leg document with no re-entry gets 19 trials a wave over a year, so 200 trials walk it 11 times (`backtest/trials.rs:87-92`). Every candle trial walks the range on its own, and again for each embargo pass (`backtest/candle_trials.rs:126-131`). A single candle run decodes each chain day twice, three times on a day with fills (`backtest/candle.rs:164`, `candles/path_source.rs:302`, `backtest/candle_fills.rs:46`).
- Ownership fixes most of it with one rule. Each decoded day has one owner, the clock's `Arc<SourceDays>`. Every consumer borrows the day inside that day's loop turn, and the day drops at the turn's end. What a later stage needs is taken as a small owned copy while the day is alive, never by keeping the day.
- So the work is mostly moving consumers into the day's loop turn (the fill candles, the candle survey, VIX), and letting one pass hold every trial of a sweep by moving each trial's finished rows to disk at the end of each day.
- A few repeats are not borrow problems: a matrix day's two passes, `check run`'s scan, the market scan's merges, the feed's pages. They get one-pass readers or batched writes.
- **Similar runs:** the replay store is the cross-run cache that exists today. It holds only the dates transcoded since its budget was set, and a run that misses it says nothing. A memo of finished trials is not built now: the key as planned would miss after every close, and the engine's source changed in 5 of the last 7 releases ([cache.md](cache.md)).
- Peak memory stays at two open days plus a job's 64 MiB of state, or drops, except T11's kept candle cells, up to one `ChainDay` more that the day budget does not count (decision 2). Results stay byte-identical, proven per task.

## Where this plan corrects the audit

| The audit says | The code at `1239c9b` | Here |
| --- | --- | --- |
| 250 days give 29 trials a wave, 7 waves for 200 trials | Waves are sized by the **calendar** span (`trials.rs:87-88`): 19 a wave, 11 waves over a year | T7 |
| Reorder so the day loop is outside the wave loop | It already is, inside a wave (`walk.rs:187`, trials stepped at `:241-251`). The work is one pass that holds every trial | T7 to T10 |
| Read VIX from the open day when `index && reads_chain` | Wrong flag: an optional chain is dropped on unreadable or untrusted days (`run_source.rs:37-41`), so VIX would turn unknown. Use `needs_chain` (`matrix.rs:78-87`), at three sites, not one | T2 |
| Candle waves share pricing as `WavePricing` does | `WavePricing` memoizes Mid-basis pricing only (`greeks.rs:116-122`, `wave_pricing.rs:69,81,100`). Candle IV and delta use `PriceBasis::Close` | T14 |
| Fill candles become a borrow of the walk's day | The walked columns cannot give a strike's raw open, high, low and close back (`candle_fills.rs:139-163` reads `ChainDay` cells). The cells must move into the day | T11 |
| A `cfg(test)` open counter proves each fix | No counter exists | T1 |
| Candle sweeps are safe with the existing wave budget | `wave_size` counts fills only (`trials.rs:33-50`); candle trials keep equity, events and path, and each writes a whole run (`candle_run.rs:156`) | T12 |
| A feed stream cannot keep state across pages | Every page of a stream runs in one `spawn_blocking` (`ssp-feed/src/stream.rs:242-247`) | T19 |
| One `OnceCell` per run file per request | `&OnceCell` is not `Send`; a handler that holds it across `.await` fails axum's `Handler` bound. Use `OnceLock` | T16 |
| Write `metrics.json` once | The previous release reads the root copy (`http/results.rs:134`, `http/view_metrics.rs:21`): rule 9 | not done |
| Postgres holds the market table and minute rows | They are parquet files under the app data folder (`market_table/rows.rs:24`, `minutes.rs:26`) | cache.md |
| The trial memo's key and manifest | The `market` part misses after every close; admin tables are given whole; a manifest of opened files misses files that are absent | cache.md |

## The ownership model (every task follows it)

1. **One owner per decoded day: the clock's `Arc<SourceDays>`.** The clock opens a day on its prefetch thread (`clock/opening.rs:25`, `thread::spawn`), so the day must be `'static`, and comes back as `Arc` (`clock.rs:63-69`; a VIX clock's day is an `Arc<DayColumns>`, held the same way). The clock starts the next prefetch only when the previous day was released (`clock.rs:109-116`), so at most two days are alive: the current one and the next.
2. **Below the root, consumers borrow:** `&SourceDays`, `&DayColumns`, `&ChainDay`, `&MatrixDay`, inside the day's loop turn. A struct that must hold the day across stages of one turn (`DayRun.day`, `VixDay::Sources`, `DayPricing.day`) holds an `Arc` clone, as today. A clone is one atomic increment, not a read.
3. **Parallel consumers use `std::thread::scope`** (`backtest/threads.rs:16`), so trials borrow the wave's inputs (`&Document`, `&RunInput`, `&SaleTicks`, `&DailySpots`, `&[MinuteRow]`) with no `Arc`.
4. **No lifetime tied to a day on anything that outlives a day.** `Runner<'a>`, `Wave<'a>`, `DaySetup<'a>`, `Today<'a>` and `DayRun<'a, D>` keep their one lifetime, for the wave's inputs, which outlive every day; they never gain one for a day. `Clock`, `Opens::Day`, `Opening`, `SourceDays`, `VixDay`, `DayPricing`, `Simulated`, `DailySpots`, `SaleTicks`, `Survey`, `RowSpill` and every `Opens` implementation stay lifetime-free: they cross the prefetch thread or outlive the day. Swapping `Arc<SourceDays>` for `&SourceDays` in `DayRun` would save one atomic a trial a day and force a day lifetime through `Runner`: do not.
5. **Move, do not copy.** A decoded `ChainDay` that a later step needs is moved into the day (`SourceDays.candle_cells`, T11), not cloned. Finished rows leave a trial by `std::mem::take` into its spill (T10).
6. **Small owned copies only for what must outlive a day** (sizes from struct layouts, estimates until measured):

   | Copy | Size | Kept for |
   | --- | --- | --- |
   | a fill's candle (`FillCandle`) | about 80 B a fill | the run |
   | fill marks (crossings, floors, togethers) | one entry an order or fill | the run |
   | a candle day's facts: expiry and `DayBars` | a few dozen bytes; about 9 KB a day for bars other than 1m | the run |
   | a candle day's minute rows | 72 B × 375 ≈ 27 KB a day | the run |
   | `DailySpots` | one bar a session | the sweep |
   | `SaleTicks` | one per group of trials | the sweep |
   | kept warm-up bars (T25) | about 18 KB a series-day of minute bars, about 1 MB of 1-second bars | K days |
   | scan records (T4) | KB a source-day | the command |

7. **Never hold decoded days across the range.** Nothing collects days. A step that needs a fact from every day takes the fact as the day passes (T13), never the day. Handing the candle survey's days to the walk would hold the whole range: about 500 × 10 MiB ≈ 5 GiB (estimate).
8. **Never across an `.await` or a request.** An HTTP handler does its `.await`s, then its file work; a per-request struct uses `OnceLock` (T16). A value that must survive an `.await` is owned and moved into the next `spawn_blocking` (the candle replay's `ChainDay`, T20). Inside one blocking task a plain borrow across pages is fine: locals of one function frame (the feed stream, T19).
9. **The day budget counts what it counts today.** `SourceDays::heap_bytes` (`clock/sources.rs:173-195`) decides `over_budget` refusals and `largest_day`. Nothing new is added to it without the operator's word (decision 2); real resident size is measured instead.

## Measurement first

The local session measures before T1 and after each task that changes a run's reads. Every number is measured once, with its command, the machine and the days (rule 19); a size not measured is marked as an estimate. The figures go in a committed report, `docs/engine/reports/<date>/e27-baseline.md`, and each task's after-figures in the same folder; nothing in `.temp/` is cited.

**M0, the baseline, at `main` before T1, on `beonedge` (one-off containers and the test stack) and on `falcon`:**

| Run | What | Where | Records |
| --- | --- | --- | --- |
| R1 | a NIFTY per-second options strategy over every per-second day | `check run`, one-off container | `timing.wall_ms`, `peak_rss_kib` (`VmHWM`), `largest_day`, `days_opened_cold`; `sha256sum` of every file under `run/` |
| R2 | a BANKNIFTY or SENSEX per-second strategy with a VIX filter (VIX from NIFTY) | same | same |
| R3 | a STOCKS matrix strategy over 20 days | same | same |
| R4 | a NIFTY candle strategy, 1m, one year | `check run --candles`, one-off container | same |
| R5 | R1 and R4 over one day, with the rows a day of each table | same | `VmHWM`; rows of `fills`, `trades`, `events`, `path`, `daily` |
| R6 | a per-second sweep of 64 trials over every per-second day | the test stack's app | job seconds, CPU seconds, the app's `VmHWM`, bytes read (`rchar`), `sha256sum` over every trial folder |
| R7 | a candle sweep of 64 trials over one year | same | same |
| R8 | opens per file for R1, R3 and R4 over a copied week | `falcon`, `strace` | opens per `.bin.zst` path |
| R9 | the store: days held, `cache_budget_gib` | live and test stack, `GET /api/v1/admin/storage` | days held per source |
| R10 | one NIFTY, one SENSEX and one stock 1MIN CHAIN day, each file copied alone into a folder with its layout | `falcon`, `check candles --candles <folder>` | `vm_hwm_kib` and `body_bytes`, an upper bound on one decoded `ChainDay` (T11, decision 2) |

The strategies come from `.temp/strategies/`; the local session names each in the report and uses the same documents, ranges and container flags at every measurement.

**A headless run on `beonedge`** (as [containers-and-deployment](../../../../manual/containers-and-deployment.md) "Running a strategy headless"; candle runs add `-v /srv/data/DATA_DOWNLOADER/OHLC:/data/candles:ro` and `--candles /data/candles --path <p> --slippage-paise <n> --iv <f> --delta <f>`):

```bash
tar -c strategy.json admin-rows.json | docker run -i --rm --pull never --name ssp-check-e27 --user 10001:10001 \
  --network none --read-only --tmpfs /tmp:rw,size=512m --cap-drop ALL --security-opt no-new-privileges:true \
  --cpus 1.5 --memory 1280m -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro \
  --entrypoint /bin/sh ssp-app:<tag> -c 'tar -x -C /tmp && mkdir /tmp/out && ssp-app check run \
  --archive /data/archive --admin /tmp/admin-rows.json --strategy /tmp/strategy.json \
  --from <first> --to <last> --out /tmp/out > /tmp/out/report.json; tar -c -C /tmp/out .' > <run>.tar
tar -x -C <folder> -f <run>.tar
jq '{days_total, largest_day, days_opened_cold, timing, peak_rss_kib}' <folder>/report.json
(cd <folder>/run && find . -type f -exec sha256sum {} + | sort -k2) > <run>.sha256
```

**A sweep on the test stack** (R6, R7): restart the app so its counters start from zero, wait for the start's `market_scan` job to end, then read the counters before and after the sweep's job.

```bash
docker restart ssp-test-app
pid=$(docker top ssp-test-app -eo pid,comm | awk '$2 == "ssp-app" {print $1}')
grep VmHWM /proc/$pid/status
awk '{print $14 + $15}' /proc/$pid/stat
docker exec ssp-test-app sh -c 'for p in /proc/[0-9]*; do [ "$(cat $p/comm)" = ssp-app ] && grep rchar $p/io; done'
docker exec -i ssp-test-postgres psql -U <user> -d <database> -tAc \
  "select extract(epoch from finished_at - started_at) from jobs where id = '<job id>'"
```

- `/proc/<pid>/stat` fields 14 and 15 are CPU ticks (`getconf CLK_TCK` a second). The decode runs on the prefetch thread while trials step, so a saving shows in CPU first and in wall time only where decoding was the slower side.
- `rchar` counts bytes read, page-cache hits included. Its change over a job, against the sum of the range's file sizes (`du -cb` over the dates' files), says how many times the job read the range.
- `VmHWM` covers the start's scan too (E9's scan peaked at 247 MiB of anonymous memory, the board README's E9 note), so a sweep's figure is the larger of the two.

**Opens per file on `falcon`** (R8), over a copy of one week's files under `.temp/data/e27-archive/`, deleted after; `strace` traces the session's own process, so no `sudo` (rule 2):

```bash
nice -n 15 strace -f -e trace=openat -o <run>.strace target/release/ssp-app check run \
  --archive .temp/data/e27-archive --admin admin-rows.json --strategy strategy.json \
  --from <first> --to <last> --out <empty folder>
grep -o '"[^"]*\.bin\.zst"' <run>.strace | sort | uniq -c | sort -rn
```

`strace -f -c -e trace=openat` gives the total alone. `-f` is needed: the clock opens on its own threads.

**Stable first.** M0 runs R1 and R6 twice; their `sha256sum` lists must match each other before any comparison rests on them. A sweep's trial folders are named by run id, which differs between sweeps, so their lists are keyed by `trial_index` through the `runs` table.

**After each task:** the runs in its row of the order-of-work table, again, on an image built from the task's commit, with the same documents, ranges and flags. The run folders' and trial folders' `sha256sum` lists must equal M0's. `daily.parquet` differs only where `data_source` names the store instead of the archive, as B4 established for store-backed runs.

## The order of work

**Engine** marks a task that changes `ssp-core`'s backtest, clock, candle or archive code, which ENG-14 allows for E27. **Re-measure** names the M0 runs repeated after it. Every task is built by the cloud agent; the local session runs the full local CI, the re-measure and the landing.

| # | Task | Part | Needs first | Engine | Re-measure |
| --- | --- | --- | --- | --- | --- |
| T1 | An open counter for tests | [per-second](per-second.md) | | yes (test hook) | none |
| T2 | VIX read from the run's own day, at its three sites | [per-second](per-second.md) | T1 | yes | R1, R2, R8 |
| T3 | A run that reads the archive while a store is given says so | [cache](cache.md) | | yes (summary only) | R9 |
| T4 | `check run` scans only what its run reads | [app](app.md) | | small (`calendar/days.rs`) | R1, R3 |
| T5 | A matrix day in one pass, and the chain's store fallback too | [per-second](per-second.md) | T1 | yes | R3, R8 |
| T6 | The candle path's small exact fixes (T6a to T6c, three commits) | [candles](candles.md) | T1 | yes | R4 |
| T7 | Sweep waves sized by trading days and measured bytes; run days and warm dates once a sweep | [per-second](per-second.md) | T1, M0's R5 | yes | R6 |
| T8 | A day's open and close fused when no trial warms | [per-second](per-second.md) | T7 | yes | R1, R4, R6 |
| T9 | Trials keep only what a trial reads | [per-second](per-second.md) | T8 | yes | R6 |
| T10 | Rows spilled per trial per day; one pass sized by live state | [per-second](per-second.md) | T9, its measured constant | yes | R6, R8 |
| T11 | Fill candles taken while the day is open | [candles](candles.md) | T1, T10 | yes | R4, R8 |
| T12 | Candle trials walked together, in groups | [candles](candles.md) | T11 | yes | R7 |
| T13 | The candle survey folded into the walk (no minute profile) | [candles](candles.md) | T12 | yes | R4, R7, R8 |
| T14 | Close-basis pricing shared per frame and per wave | [candles](candles.md) | T6 (T6a's counter), T12 | yes | R4, R7 |
| T15 | Analysis outputs checked against the row's summary | [app](app.md) | | no | none |
| T16 | A run's files read once per request | [app](app.md) | | no | the run page's routes, timed |
| T17 | The market scan by date: one NIFTY marks day, merges per chunk | [app](app.md) | | no (market table) | a scan's job seconds |
| T18 | Feed candles grouped by origin | [app](app.md) | | no (feed) | the feed's memory test |
| T19 | A feed stream keeps its scan and cursors across pages | [app](app.md) | T1 (its count test) | no (feed) | the feed's memory test |
| T20 | The candle replay reads its day once | [candles](candles.md) | T13 | yes | a replay's open, timed |
| T21 | Candle catalogue headers from the kept expiries | [candles](candles.md) | T1 (its count test) | yes (catalogue) | a submit's time |
| T22 | **Only if measured:** the minute-profile survey folded (`MinuteBook`) | [candles](candles.md) | T13 | yes | R4, R7 |
| T23 | **Only if measured:** hybrid trials grouped | [candles](candles.md) | T12 | yes | a hybrid sweep |
| T24 | **Only if measured:** one listing per run (`DayIndex`); store metadata once a date | [per-second](per-second.md) | T7 | yes | R1, R6 |
| T25 | **Only if measured:** warm-up bars kept after a gap; warm days through the store | [per-second](per-second.md) | T10 | yes | R1, R6 |
| T26 | **Only if measured:** embargo reruns from a checkpoint | [per-second](per-second.md) | T10 | yes | a BTST walk-forward |
| T27 | **Only if measured:** run files kept across requests, under a byte cap | [app](app.md) | T16 | no | the run page's routes, timed |
| T28 | The close: docs, evidence, records | below | every built task | no | none |

Tasks with no "needs first" between them can be built in parallel; T15 to T19 and T21 touch no file the engine tasks touch, though the count tests of T19 and T21 use T1's hook. A task marked **only if measured** is built only when the re-measure of the tasks before it shows the repeat still costs time; the local session says so in its reply.

## How each task is built and proven

- **One commit per task** (T6's sub-tasks are separate commits), subject `type(scope): what it does (E27 T?)`, the body the log (rule 16). The workspace's tests pass at every commit.
- **Tests first, each seen failing on its assertion** (rule 12). A new count test fails today on its count. A test for a new function that first fails only to compile, or a guard that passes today, is proven once by breaking the code by hand; say how in the commit body.
- **Byte-identical results.** Every task keeps these green, untouched: `golden.rs`, `golden_seconds.rs`, `golden_seconds_replay.rs`, `golden_matrix.rs`, `golden_candles.rs`, `golden_hybrid.rs`, `golden_candle_replay.rs`, `determinism.rs` (all under `tests/unit/core/backtest/`), plus the guards each task names. Locally, the re-measure's `sha256sum` lists equal M0's. If a file differs, that is a finding for the report, never a reason to narrow a comparison. Never weaken a failing test.
- **No stored format changes** (rule 9). No task adds, drops or reorders a stored field. The only new file, T10's `.rows.spill`, lives only inside a trial's `.partial` folder and is removed before the folder is finished.
- **Files under 400 lines** (rule 14). `backtest/candle_run.rs` is at 398, `candles/stock_source.rs` at 376: the first task to touch each splits it.
- No comments in source, no `#[allow]`, every field wired, no `unsafe` (the workspace denies it).
- **Journeys:** run the ones a task names before pushing, or say in the report which were not run (the board README's round 3 note).
- **Docs:** each task names what it changes; T28 writes the rest.

**T28, the close.** The cloud writes, in one docs commit: [simulator.md](../../../../engine/next/simulator.md)'s "A sweep shares its days" (`:86` says B7 sizes waves "from the measured state per trial"; the code uses a flat 1 KiB a row, `trials.rs:16`: correct it to what T7 and T10 build, rule 20), its Memory paragraph (`:78`), `docs/manual/containers-and-deployment.md` for `check run`'s new report fields (T3, T4) and the market scan's `merges` (T17), [http-api](../../http-api.md) where an answer changes (T15's figures, T17's job summary), and a status line on the audit and the trial-cache plan naming this plan. The local session writes the evidence report and tally's records.

## Caching for similar runs (the detail is in [cache.md](cache.md))

- **(a) The replay store is the cross-run cache for per-second days today.** Builder runs read it when the app has `SSP_CACHE_DIR` (`jobs/builder_tables.rs:95-101`). But only new dates are transcoded after each scan, and only while `cache_budget_gib` is set (`jobs/transcode.rs:198-200`); older dates fall back to the archive silently (`store/day_source.rs:32`). T3 makes a run say how many days it read from the archive while a store was given, and cache.md gives the local session's step to fill the store.
- **(b) The trial memo is not built now.** The key as planned misses after every close, the admin tables it would hash are given whole, and the engine's source changed in 5 of 7 release steps from 1.0.0 to 1.5.0. cache.md records the corrected key for later and the query that decides whether exact repeats matter.
- **(c) IV and Greeks are not stored.** One solve is 0.35 µs (the audit, measured on the cloud box). Share Close-basis pricing per frame and per wave instead (T6a, T14).

## Decisions for the operator

Rule 10: these are not decided here. Each task builds the meanwhile named.

1. **The engine freeze: decided** (ENG-14, 2026-12-22). It is lifted for E27 as a whole, on two conditions: every task keeps every run's and trial's files byte-identical, and T22 to T27 wait for the re-measure before them.
2. **A candle day's kept chain cells and the day budget (T11).** Moving the `ChainDay` into the open day adds up to one `ChainDay` a day, about 4 to 11 MiB (estimate), that `SourceDays::heap_bytes` would not count. Leaving it out keeps every refusal and `largest_day` as today; counting it is honest but can refuse a day near the 160 MiB budget that runs today. Meanwhile: left out, and the resident size measured.
3. **One pass a sweep (T10).** A stop or a deploy (DEP-7) mid-sweep then restarts the whole pass, where today it loses only the current wave (finished trials are kept, `jobs/sweep.rs:302-308`). The progress line counts days, and trials done jump at the end. Accept, or cap the trials a pass (for example 64) for finer resumption. Meanwhile: no cap.
4. **`metrics.json` at the run's root stays.** Writing it once would break a rollback (rule 9) to save one small file a run. Confirm the audit's single-copy idea is dropped. Meanwhile: both copies.
5. **The live replay store (T3's ops step).** The budget is the operator's (rule 7), and so is filling older dates on live. Meanwhile: the test stack only.
6. **The repeat-count query on live's database** (cache.md, read-only), which decides whether the trial memo is ever worth building. Meanwhile: not run.

## What not to do

- **No cache of decoded days,** in memory or on disk beside the replay store. A sweep walks days in order; a cache smaller than the range gets no hits (250 days × about 118 MiB ≈ 29 GiB, estimate), and a job holds two days inside 384 MiB.
- **No Postgres for market data.** A decoded NIFTY day is 90 to 131 MiB; `ssp-postgres` is capped at 1 GiB and serves sessions and jobs. Moving a day over the socket (0.3 to 0.6 s, estimate) is no faster than the archive's 0.43 s and slower than the store's measured 0.285 s.
- **No mmap of the compressed files.** Every reader still decompresses zstd into its own buffers; mmap helps only uncompressed files, and none is on the hot path.
- **No streaming of rows into the final parquet.** `write_table` writes one `RecordBatch` (`results/table.rs:33-46`); feeding day batches to an open `ArrowWriter` changes page and row-group boundaries, so the bytes could differ. Spill, then write once (T10).
- **Do not drop the root `metrics.json`:** the previous release reads it for the base view, so a rollback would break (rule 9, decision 4).
- **No day lifetime on `Runner`, `Today` or `DayRun`** (rule 4 of the model).
- **Do not hand the candle survey's days to the walk:** it holds the whole range. Fold the survey in (T13).
- **Do not keep NIFTY's QUOTES day open beside another underlying's in the market scan:** a zero-column NIFTY day is enough (T17).

## The report (one message, with the push)

- the branch and its tip;
- each task's commit, its tests and how each was seen failing;
- the checks run, with their numbers, and the journeys not run;
- the golden and determinism results;
- anything not done, and why;
- questions, each with the choice made meanwhile.

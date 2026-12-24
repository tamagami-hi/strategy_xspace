# E27: read each file once, the evidence (2026-12-23)

**Status, added later on 2026-12-23:** the new engine has been live as release 1.6.0 since 19:36 IST that day, so the recommendation below is carried out and "not yet on the live stack" no longer holds. Release 1.6.0 (`9bcba8e2`) runs the same engine code as the build measured here, `1.5.1-dev.1952.g6575f564b`: between the two commits no file differs under `crates`, `migrations`, `docker`, `ui`, `python` or `config`, and `Cargo.toml` and `Cargo.lock` differ only in the version number of the project's own three crates. Two sweeps were run again on the 1.6.0 image itself, the 64-trial one on 1m candles and the 8-trial one per second. Every file matched 1.5.0's except each trial's `run.json` and `view.json`, which hold that version number and differ in nothing else. Everything below is as it was written before the release, and no figure is changed. **Added on 2026-12-24:** 1.6.0 has one rare defect that this check could not see: in a candle sweep or walk-forward over `spike()`'s number of days or its series, whose first walked day is a special session that closes early and where an earlier day has a gap after that close, a trial could see earlier days that its own run does not; no stored sweep on either stack was affected, and `088e10d1` fixes it on `main` but is not live yet.

**Recommendation: take the new engine live.** Every result is the same, minute-data sweeps are about 4 times faster, and no job measured took more than 4% longer.

**What this records:** the re-measure of [E27](../../../plans/next/board/e27-read-once/README.md)'s T1 to T21 against release 1.5.0, on `beonedge`: whether every result stayed byte-identical (ENG-14's condition), and what changed in time, CPU, bytes read and memory. It was measured on its branch and landed on `main` the same day. It is not yet on the live stack.

**The answer:**

- **Results:** every run and every sweep trial has the same bytes on both engines: seven single runs, three stock runs and five sweeps, 416 trials in all. Read row by row, the app's 541,180 trades and 1,081,572 fills are the same ones (§6). One kind of file differs, the analyses' `job.json`, which holds only the job's own ids, paths and seed (§3).
- **Large gains:** on 1m candles, a sweep of 216 trials over seven years took 10.6 minutes where 1.5.0 took 43.5, and one of 64 trials over a year 33.5 s against 129.0 s. A stock run over a matrix took 72.1 s against 140.4 s.
- **Small gains:** single per-second and hybrid runs took 4% to 21% less time and single candle runs 14% to 45% less, all through `check run` (§2 says why the app may gain less). A per-second sweep with re-entries took 9% less, twice (§4).
- **No gain:** per-second sweeps on two legs took 1% longer with 64 trials, with about 22% less memory, and 4% longer with 8 (§4).

## 1. How it was measured

- **Engines:** 1.5.0 (`ba701a8f`) and `1.5.1-dev.1952.g6575f564b` (`6575f564`, the branch with T1 to T21).
- **Machine:** `beonedge`, an Intel Core i7-7700 (4 cores, 8 threads) with 14,917 MiB of memory, shared with other services. Everything ran on 2026-12-23 after 16:15 IST, one job at a time.
- **Order:** single runs in four passes, 1.5.0 twice and then the new engine twice. A planned third pass of 1.5.0 was skipped, because its first two already agreed. The app's jobs ran on 1.5.0 and on the new image; the two per-second sweeps of 64 trials ran twice on each, the others once.
- **What was not separated:** T1 to T21 were measured together, not task by task as the plan asked, so no gain here is credited to one task by measurement.

**Single runs** ran in one-off containers with no network, the archive and candles mounted read-only:

```bash
docker run -i --rm --pull never --name ssp-check-e27 --user 10001:10001 --network none --read-only \
  --tmpfs /tmp:rw,size=512m --cap-drop ALL --security-opt no-new-privileges:true --cpus 1.5 --memory 1280m \
  -v <archive>:/data/archive:ro -v <candles>:/data/candles:ro -v <market rows>:/data/app/market:ro \
  --entrypoint /bin/sh ssp-app:<tag> -c '<unpack the documents, then the line below>'
ssp-app check run --archive /data/archive --admin admin-rows.json --strategy <document>.json \
  --from <first> --to <last> --out /tmp/out <flags>
```

The flags were `--data /data/app` for the per-second expression run; `--candles /data/candles --path adverse --slippage-paise 0 --delta black76` for candles, with `--iv black76` for the candle expression run and `--hybrid` for the hybrid one; none for the others. Time is the report's `timing.wall_ms`, memory its `peak_rss_kib`. Every file under `run/` was compared by `sha256sum`, and `report.json` without the fields that hold timings and read counts (`timing`, `peak_rss_kib`, `days_opened_cold`, `archive_days`, `scanned`).

**App jobs** were queued through the test stack's own API, in an app container of 6 CPUs and 6 GiB, with `builder_job_memory_mib` 1024. Both thread settings for sweeps were 6. The per-second one, `sweep_threads_seconds`, had been 5 and was raised before the first sweep, so both engines ran at 6. Wall time is `finished_at - started_at` from the jobs table. CPU is the container's `cpu.stat`. Bytes read are the `ssp-app` process's `rchar`, which counts page-cache hits. Peak memory is the container's `anon`, sampled every 2 s. Every trial's files were hashed and keyed by trial number, leaving out the Python worker's folder.

## 2. Single runs

All seven are identical on both engines, in both passes, and 1.5.0 is identical to itself. Each cell is pass 1 / pass 2:

| Run | Range | Days traded | 1.5.0, s | New, s | Change | 1.5.0, MiB | New, MiB | Files |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| NIFTY four legs, VIX over 12, per second | 2026-07-23 to 12-22 | 75 of 105 | 81.74 / 79.58 | 70.37 / 72.47 | −12% / −9% | 336 / 335 | 332 / 341 | 17 |
| SENSEX four legs, VIX over 12, per second | 2026-07-23 to 12-22 | 75 of 105 | 113.99 / 113.77 | 105.80 / 104.94 | −7% / −8% | 356 / 366 | 337 / 340 | 17 |
| NIFTY future on a spot and IV condition, VIX over 12, per second | 2026-08-10 to 12-22 | 89 of 93 | 139.68 / 140.02 | 110.22 / 110.96 | −21% / −21% | 405 / 416 | 391 / 408 | 17 |
| NIFTY expression strategy, per second | 2026-09-01 to 12-22 | 64 of 77 | 315.41 / 314.27 | 301.29 / 302.44 | −4% / −4% | 391 / 382 | 404 / 383 | 17 |
| NIFTY delta sell, 1m candles | 2025-12-01 to 2026-11-30 | 247 of 247 | 7.34 / 7.34 | 4.07 / 4.09 | −45% / −44% | 86 / 92 | 103 / 103 | 18 |
| NIFTY expression strategy, 1m candles | 2025-12-01 to 2026-11-30 | 211 of 247 | 9.10 / 8.13 | 6.97 / 6.93 | −14% / −15% | 99 / 101 | 112 / 108 | 18 |
| NIFTY delta sell, hybrid | 2026-06-01 to 10-30 | 106 of 106 | 49.83 / 49.95 | 44.98 / 45.74 | −10% / −8% | 349 / 352 | 368 / 324 | 18 |

- "Change" is each new pass against 1.5.0's second pass. The candle expression run's two passes on 1.5.0 differ by 11%, so its change is approximate.
- The two four-leg runs left out 28 days on both engines.
- **The app may gain less on index option runs.** T4 removed work that only `check run` does: before a run it also decoded every INDICES_FnO day of the range, which an option strategy never reads. A run started in the app never did that. The report's own times do not separate it (`run_ms` and `wall_ms` differ by about 10 ms), so how much of the three option runs' 7 to 13 seconds is T4's is not known.
- **Memory** is about level for the per-second and hybrid runs. The two candle runs peak 7 to 17 MiB higher, at 103 to 112 MiB.

## 3. The stock runs

The plan's R3, a strategy over the STOCKS matrix, ran through the app, because `check run` refuses stocks. It is RELIANCE cash against its future, 2026-11-24 to 12-22, once on each engine:

| | 1.5.0 | New | Change |
| --- | --- | --- | --- |
| Wall, s | 140.4 | 72.1 | −49% |
| CPU, s | 147 | 79 | −46% |
| Read, MiB | 8,647 | 4,613 | −47% |
| Peak memory, MiB | 319 | 189 | −41% |

Reading about half the bytes agrees with T5, which reads a matrix day in one pass where 1.5.0 took two.

Of its 18 files, 17 are identical. The other, `analysis/base/job.json`, was compared line by line: it differs only in the run, analysis and job ids, the folder paths that contain them, and the seed, which the app derives from the run id (`jobs/analysis.rs`). No result is in that file.

**On 1m candles,** two short runs, also through the app: two stocks together took 1.7 s against 3.2 s (read 152 MiB against 252), and a stock future 0.2 s on both. Their files are identical too but for `job.json` in the base and attribution analyses, compared the same way. A first try, RELIANCE cash against its future from 2026-06-01, was refused by both engines alike (`422 not_backtestable`, `no_lot_size`): the range began before that future's lot sizes.

## 4. Sweeps of 8 and 64 trials

All four sweeps are identical, trial by trial.

| Sweep | Engine | Wall, s | CPU, s | Read, MiB | Peak memory, MiB | Files |
| --- | --- | --- | --- | --- | --- | --- |
| 1m candles, two legs, 2025-12-01 to 2026-11-30 | 1.5.0 | 129.0 | 723 | 26,161 | 691 | 1,152 |
| | New | 33.5 | 88 | 1,546 | 354 | 1,152 |
| Per second, two legs, 2026-07-23 to 12-22 | 1.5.0, first | 243.7 | 1,280 | 1,838 | 603 | 768 |
| | 1.5.0, second | 245.4 | 1,306 | 1,869 | 618 | 768 |
| | New, first | 247.6 | 1,312 | 1,988 | 457 | 768 |
| | New, second | 247.3 | 1,311 | 2,014 | 489 | 768 |
| Per second, four legs with two re-entries each, 2026-07-23 to 12-22 | 1.5.0, first | 468.5 | 2,393 | 7,385 | 519 | 768 |
| | 1.5.0, second | 472.6 | 2,404 | 7,442 | 512 | 768 |
| | New, first | 428.4 | 2,299 | 1,940 | 469 | 768 |
| | New, second | 429.2 | 2,288 | 1,995 | 438 | 768 |
| Per second, two legs, 8 trials, 2026-07-23 to 12-22 | 1.5.0 | 48.3 | 187 | 1,821 | 437 | 96 |
| | New | 50.0 | 185 | 1,831 | 437 | 96 |

**The re-entry sweep's first 1.5.0 run was not clean:** the local session ran a folder search on the same disk during it, stopped at 17:46:12, and the sweep ended at 17:47:07. The second pair had no such search and agrees with the first within 1%.

**Why the sweeps of 64 differ** is how often each engine reads the range, worked out from the grouping code of both (`backtest/trials.rs`, `backtest/candle_trials.rs`, `backtest/candle_walk.rs`):

| Sweep | 1.5.0 reads the range | New engine reads it |
| --- | --- | --- |
| Candles, 64 trials, 247 days | 64 times, once a trial | 11 times, 6 trials at a time |
| Per second, two legs | once (up to 85 trials a group over 153 calendar days) | once (up to 64 a group) |
| Per second, four legs, two re-entries each | 4 times, 17 trials a group | once |

- **Candles:** 3.9 times faster, 8.2 times less CPU, 17 times fewer bytes read and 49% less memory.
- **The two-leg per-second sweep gained no time, because there was no repeated read to remove.** 1.5.0 estimates a trial's memory from its legs and days, and two legs with no re-entry are small enough for all 64 trials to share one pass already. The new engine writes each trial's rows to disk at each day's end and reads them back. On these four sweeps memory was about 22% lower, time about 1% longer and bytes read 8% higher.
- **The re-entry sweep read 3.8 times fewer bytes but took only 9% less time,** in both pairs. CPU fell by 4 to 5%, so stepping 64 trials through every second is most of the work, and reading less does not change that.
- **More than 64 trials of a small per-second strategy could be slower.** By the same code, 200 trials on two legs over this range would be 3 passes on 1.5.0 and 4 on the new engine. This was not measured, but the 8-trial and 64-trial sweeps put a pass at about 24 CPU seconds and a trial at about 20, so one more pass would add under 1% to such a sweep's CPU.

## 5. The candle sweep of 216 trials over seven years

NIFTY on 1m candles, 216 trials on two legs, 2019-01-01 to 2025-12-31, with a filter to expiry days. By the code, 1.5.0 reads the range 216 times and the new engine 36, 6 trials at a time.

| Engine | Wall, s | CPU, s | Read, MiB | Peak memory, MiB | Files | Identical |
| --- | --- | --- | --- | --- | --- | --- |
| 1.5.0 | 2,608.4 | 14,593 | 418,628 | 741 | 3,888 | |
| New | 637.8 | 2,003 | 23,460 | 650 | 3,888 | all |

- **4.1 times faster, 7.3 times less CPU, 17.8 times fewer bytes read.**
- **What else used the disk:** the local session counted folder sizes (`du`) from 17:49:57 to 17:51:44, inside 1.5.0's sweep, and the FYERS download ran beside both engines from 17:59. Neither comes near the 33 minutes between them.

**What the remaining time is spent on.** Four short sweeps over the same range, 2 and 6 trials with and without the expiry filter, ran twice each on the new engine, all in one pass:

| Trials in the pass | Wall, s | CPU, s | Peak memory, MiB |
| --- | --- | --- | --- |
| 2 | 14.5 to 14.9 | 24 to 25 | 323 to 367 |
| 6 | 17.6 to 18.0 | 53 to 57 | 443 to 672 |

- **A pass costs about 9 CPU seconds and a trial about 8.** Those two figures give 1,989 s for 36 passes and 216 trials; the sweep used 2,003 s. So stepping the trials is now over 80% of the work, where 1.5.0 spent most of its time reading.
- **One pass for all 216 trials would save at most about 16% of the CPU.** It could still shorten the wait, because reading a day is one thread's work and the trials use all six, but no figure for that was measured.

## 6. The trades themselves

The operator asked on 2026-12-23 for a check that no trade is dropped to save work. The checksums already cover every trade and fill file. As a second check, `trades.parquet`, `fills.parquet` and `daily.parquet` of every trial were opened on both engines and compared as tables, and the trades matched one by one on contract, side, quantity, entry and exit time, both prices and exit reason:

| Job | Trials | Trades | Fills | Missing or extra in the new engine |
| --- | --- | --- | --- | --- |
| Candles, 216 trials | 216 | 493,018 | 985,248 | 0 |
| Per second, re-entries | 64 | 21,677 | 43,354 | 0 |
| Candles, 64 trials | 64 | 19,436 | 38,872 | 0 |
| Per second, two legs | 64 | 6,068 | 12,136 | 0 |
| Per second, 8 trials | 8 | 869 | 1,738 | 0 |
| Three stock runs | 3 | 112 | 224 | 0 |
| **All** | **419** | **541,180** | **1,081,572** | **0** |

- Total net P&L, quantity and days traded are equal for every job, and so are the metrics and parameters the database holds for each of the 416 trials. No trial is without trades. The repeats of the two per-second sweeps agree as well and are not counted twice here.
- The stock runs' net P&L is unknown on both engines, because their brokerage, and the GST on it, is unknown under the plan used. Their gross P&L is equal.
- A run records the trades of every day and applies its filters in the view: a trial of the 216 holds 1,722 trades, of which its view keeps the 360 on expiry days.

## 7. Checks on the branch

`tools/ci/local.sh` on `falcon`, 2026-12-23:

- **At `52ac5132`:** 4,711 Rust and 3,130 Vitest tests passed, and the release checks passed. Python had 1,688 passed, 8 skipped and 1 failed, `test_the_written_metrics_are_regenerated_when_what_made_them_changes`.
- **The failure** was a stale stamp, not a changed figure: T16 edited `metrics/stored.rs`, one of the sources the shared metrics fixture is stamped with. Regenerating it (`python3 tests/python/fixtures/metrics/generate/regenerate.py`) left every figure byte-identical and changed one digest in `manifest.json` (`6575f564`). That file's 36 tests then passed; the rest of the Python suite was not run again.
- **At `6575f564`:** all 227 browser journeys passed, in five shards.
- **At `76442522`,** the same engine rebased onto `main` with the day's downloader change: the whole Python suite and the release checks passed. No file under `crates` or `ui` differs from `6575f564`.
- **The diff** from `main` `240a2fa5`: `crates` 93 files, +3,254 −965; `tests` 51 files, +2,453 −142. No golden or determinism test changed, and there is no migration, no `unsafe` and no added `#[allow]`.

## 8. Open

- **The two memory constants stay as they are.** The plan left both to be measured here:
  - `LIVE_TRIAL_BYTES`, 1 MiB (`backtest/trials.rs`), caps a per-second pass at 64 trials. Peak memory with 64 trials was 1 to 52 MiB over the 437 MiB of the 8-trial sweep, so at most 0.93 MiB a trial.
  - `CANDLE_DAY_STATE_BYTES`, 64 KiB (`backtest/candle_walk.rs`), keeps candle groups at the thread count, 6 here. Four more trials added 45 MiB each on average and 81 MiB at the most, over 1,731 days: 27 to 48 KiB a day. At 48 KiB neither candle sweep's groups would be larger than 6.
  - Larger candle groups would need each trial's rows moved to disk every day, as per-second trials now do. That is new work, and §5 bounds what it could save.
- **T22 to T27: none is needed before going live.** They are built only where a repeat still costs time (ENG-14). T23, grouping the trials of a hybrid sweep, is the one to measure first: a hybrid sweep still reads the range once a trial.
- **Not measured:** the effect of T15 to T21 on the results pages, the market scan, the feed, the candle replay and the catalogue; and the plan's R5, R8, R9 and R10.

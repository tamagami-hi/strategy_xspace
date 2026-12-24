# E27 T23 on real data: the same bytes, and a hybrid sweep that fits its budget (2026-12-24)

**Result: identical.** Every file of every trial that the new sweep engine wrote is byte for byte the file the engine before wrote, in all 33 sweeps and walk-forwards compared: 413 trials, 7,266 files. 89 of those trials were also run alone, as single runs of the same document, and gave the same files but for the two fields named in §1. ENG-14's condition for landing is met on what was run.

**A hybrid sweep of 8 trials on 6 threads now fits the job budget of 1,024 MiB:** it peaks at 459 to 546 MiB, where it took 1.7 GiB. It reads a quarter as much and takes a third of the CPU.

**One kind of sweep got slower:** a hybrid sweep over the number of days in `spike()` (§4).

**What this records:** the check on real data before `track/hybridgroup` lands: a hybrid sweep's trials walk each day together (`0d7cffdd`, E27 T23), a candle trial reads only the `spike()` days its own run reads (`088e10d1`), and a panic in a group ends the job cleanly (`a27680a3`). It ran on `beonedge`'s test stack on 2026-12-24, 04:05 to 08:15 IST.

- **The new engine:** `1.6.1-dev.2024.gf7cf85d12`, on the test stack.
- **The engine before:** `1.6.1-dev.2002.gcf2bed889`. Its sweeps of the night before were still on the stack. For every sweep it had not run there, it ran beside the stack in a container of its own (§1).

This is evidence about the engine, not a study: no profit figure is given.

## 1. How it was compared

- **What a trial's files are:** the 18 files the app writes for a trial on candles or hybrid, 12 for one per second. They are the fills, trades, daily rows, equity, events, path, metrics, sale floors, orders and `run.json`, and the base view's own files. Each was compared by its sha256.
- **No field had to be left out between the two engines.** A trial's files hold no run id, path, time or seed. They name the strategy and its version, and both engines ran the same version.
- **Against a single run, four files are compared without one line each.** The rest of each is compared byte for byte:
  - `strategy.version` in `run.json` and in the view's `view.json`: a single run needs a saved version of the document with the trial's values in it, so its number differs.
  - `trades_dropped` in `metrics.json` and in the view's copy, for a walk-forward's trials only: a window's trial states it, 0 here, and a single run has no such line.
- **The engine before, beside the stack:** its own image in a one-off container, with a copy of the test stack's database without its accounts, and the archive, candle, lot and SPAN files read-only. It was handed each sweep as the stack had queued it, with the same ids. To check the arrangement, it first ran the hybrid sweep of 2 trials, whose files were known: 36 of 36 the same.
- **The comparison can fail:** two different trials of one sweep, compared the same way, differ in 13 of 18 files, and the first differing row of each is named. An empty comparison counts as a failure.
- **The swept values matter:** in every sweep the trials' trades files differ from one another. In the walk-forwards a few repeat, since two settings can trade alike in a short window.
- **The documents:** two NIFTY options sold by delta, 2 or 8 trials; an overnight straddle from 15:00 to 09:20 the next day, over its stop; a positional straddle, over its stop; a put sold on `spike("atm_iv", …)`, over its threshold and over its number of days; one on `last_when(…)`, over how long it remembers; RELIANCE bought in cash against its future, over the stop.

```bash
ssp_test.sh drive --file t23.py --file <document>.json ... -- study t23.py rerun <old sweep> <name>    # the same version, settings and range again
ssp_test.sh drive ... -- study t23.py sweep <kind> <name>                                              # POST /api/v1/sweeps or /sweeps/walk-forward
ssp_test.sh drive ... -- study t23.py plan <kind> <sweep>                                              # a version with each trial's values
ssp_test.sh drive ... -- study t23.py one <kind> <strategy> <version> <from> <to> <name>               # POST /api/v1/runs
find . -type f ( -not -path './analysis/*' -o -path './analysis/base/view/*' ) -exec sha256sum {} +    # in each trial's folder
```

## 2. The sweeps the engine before had run

All identical with `dev.2002`. "Beside the stack" means that it ran the sweep for this check; the other old files were written on the night of 2026-12-23 to 24.

| Sweep | Range | Trials | Files | Compared with |
| --- | --- | --- | --- | --- |
| Hybrid, delta sell | 2026-06-01 to 12-22 | 2 | 36 | `dev.2002`; again beside the stack; 1.6.0 (3 runs) |
| Hybrid, delta sell | 2026-06-01 to 12-22 | 8 | 144 | `dev.2002`; 1.6.0 (3 runs) |
| Hybrid walk-forward, 40 days in and 20 out | 2026-06-01 to 12-22 | 45 | 810 | `dev.2002`; 1.6.0 |
| Candles, delta sell | 2026-06-01 to 12-22 | 2 | 36 | `dev.2002`, run beside the stack; 1.6.0 |
| Candles, delta sell | 2026-06-01 to 12-22 | 8 | 144 | `dev.2002`, run beside the stack; 1.6.0 |
| Candles, delta sell | 2025-07-01 to 12-31 | 8 | 144 | `dev.2002`; 1.6.0 |
| Candles, delta sell | 2025 | 8 | 144 | `dev.2002`, run beside the stack; 1.6.0 |
| Candle walk-forward, 40 and 20 | 2025 | 90 | 1,620 | `dev.2002`; 1.6.0 |
| Candles, `spike()` put over its threshold | 2025 | 2 | 36 | `dev.2002`, run beside the stack; 1.6.0 |
| Candles, `spike()` put over its threshold | 2025 | 8 | 144 | `dev.2002`, run beside the stack; 1.6.0 |
| Candle walk-forward, overnight from 09:16 | 2025 | 50 | 900 | `dev.2002`, run beside the stack; not 1.6.0, see below |
| Per second, delta sell | 2026-07-23 to 12-22 | 2 | 24 | `dev.2002`, run beside the stack; 1.6.0 (2 runs) |
| Per second, delta sell | 2026-07-23 to 12-22 | 8 | 96 | `dev.2002`, run beside the stack; 1.6.0 (2 runs) |
| Per-second walk-forward, overnight from 09:16 | 2026-09-01 to 12-22 | 5 | 60 | `dev.2002`, run beside the stack; not 1.6.0, see below |
| Per-second walk-forward, overnight from 15:00 | 2026-09-01 to 12-22 | 5 | 60 | `dev.2002`, run beside the stack; 1.6.0 |
| Per second, overnight from 15:00 | 2026-09-01 to 10-29 | 4 | 48 | `dev.2002`, run beside the stack; 1.6.0 |
| Per second, overnight from 15:00 | 2026-11-02 to 11-30 | 4 | 48 | `dev.2002`, run beside the stack; 1.6.0 |

- **Repeats:** the hybrid sweeps ran three times on the new engine and are compared with four old ones each, all identical.
- **Two comparisons with 1.6.0 differ, as they should.** The overnight walk-forwards entering at 09:16 have other trades than on 1.6.0. The fixes for overnight strategies came after it and before the engine compared here: they enter again after a missed entry (ENG-16, `b45a6b94`) and read each day in the day's own form (ENG-17, `72b2e799`). `dev.2002`, which has both, gives the same bytes as the new engine.

## 3. Sweeps nobody had run

Each ran on both engines. "Alone" is the number of trials also run as single runs on the new engine. All identical.

| Sweep | First | Range | Trials | Files | Trades | Alone |
| --- | --- | --- | --- | --- | --- | --- |
| Delta sell | minutes | 2026-06-01 to 12-22 | 8 | 144 | 1,280 | 8 |
| Delta sell, walk-forward 40 and 20 | seconds | 2026-06-01 to 12-22 | 45 | 810 | 1,891 | 45 |
| Delta sell, walk-forward 40 and 20 | minutes | 2026-06-01 to 12-22 | 45 | 810 | 1,908 |  |
| Overnight from 15:00, over its stop | seconds | 2026-06-01 to 12-22 | 3 | 54 | 1,032 | 3 |
| Overnight from 15:00, over its stop | minutes | 2026-06-01 to 12-22 | 3 | 54 | 1,032 | 3 |
| Overnight from 15:00, walk-forward 40 and 20 | seconds | 2026-06-01 to 12-22 | 20 | 360 | 1,448 |  |
| Positional, 4 days to 1 before expiry, over its stop | seconds | 2026-06-01 to 12-22 | 3 | 54 | 276 | 3 |
| `spike()` put over its threshold | seconds | 2026-06-01 to 12-22 | 3 | 54 | 680 | 3 |
| `spike()` put over its threshold | minutes | 2026-06-01 to 12-22 | 3 | 54 | 686 | 3 |
| `spike()` put over `spike()`'s days: 5, 10, 15 | seconds | 2026-06-01 to 12-22 | 3 | 54 | 698 | 3 |
| `spike()` put over `spike()`'s days: 5, 10, 15 | candles only | 2025 | 3 | 54 | 1,452 | 3 |
| `last_when()` over 5, 10 and 30 minutes | seconds | 2026-06-01 to 12-22 | 3 | 54 | 852 | 3 |
| `last_when()` over 5, 10 and 30 minutes | minutes | 2026-06-01 to 12-22 | 3 | 54 | 852 | 3 |
| RELIANCE cash against its future | seconds | 2026-08-26 to 12-22 | 3 | 54 | 450 | 3 |
| RELIANCE cash against its future | minutes | 2026-08-26 to 12-22 | 3 | 54 | 474 | 3 |
| RELIANCE cash alone | seconds | 2026-07-06 to 08-21 | 3 | 54 | 75 | 3 |

- **Changes of source, NIFTY.** Seconds first, the range is 65 days on candles, then 77 per second. Minutes first, it is 141 days on candles, then one per second, the last (2026-12-22, which the candles do not hold yet).
- **Changes of source, the stock.** Its future has no lot before the September contract, so that sweep starts on 2026-08-26, when the archive already holds every day: 81 days per second, or 80 on candles and one left out. It never changes source. The cash alone needs no lot, so its sweep crosses the change: 13 days on candles, then 22 per second, with trades on both.
- **A walk-forward across the change:** the windows are 40 sessions in and 20 out. Seconds first, the second window's test and the in-sample of the third and fourth hold days of both kinds.
- **The overnight walk-forward** has a trade open at the end of 6 of its 10 ranges. In those 12 trials the range is walked a second time and 4 trades are dropped, and that path gives the same files on both engines too.
- **The sweep's own files** were compared for the 29 sweeps both engines ran under the same ids: `summary.parquet` and `charged.json` are the same in all 29, `validation.json` in 15. In the other 14 it differs only in the figures that count the strategy's other trials, of which the two databases held different numbers.

## 4. What it costs

**The hybrid sweeps,** 2026-06-01 to 12-22, 142 days, 6 threads. The figures for the engine before are from [e27-only-if-measured](e27-only-if-measured.md) §2, measured the same way: the `ssp-app` process's own CPU, bytes read and anonymous memory, sampled every 0.2 s.

| Trials | | Time, s | CPU, s | Read, MiB | Peak memory, MiB |
| --- | --- | --- | --- | --- | --- |
| 2 | before | 53.8 / 44.6 | 142 / 129 | 3,904 / 3,905 | 965 / 974 |
| | **now** | 50.4 / 55.3 / 37.4 | 81 / 80 / 69 | 1,973 / 1,956 / 1,957 | 431 / 458 / 464 |
| 8 | before | 163.6 / 154.2 | 781 / 758 | 15,613 / 15,616 | 1,735 / 1,715 |
| | **now** | 117.9 / 124.2 / 80.3 | 257 / 269 / 238 | 3,830 / 3,833 / 3,836 | 459 / 484 / 546 |

- **Memory:** 8 trials on 6 threads fit the budget with almost half of it left. The app held 67 to 167 MiB before each of these jobs, included in the peaks. No hybrid sweep or walk-forward here went above 546 MiB. The advice to run them with `sweep_threads_candles` at 2 no longer holds.
- **Time:** the first two of each three ran while a check of the market data feed and a FYERS download worked on the same machine, the third after the download had stopped. 80 s is more than the 53 to 61 s that report estimated, because 8 trials over 142 days are two passes, 6 trials and then 2, so the range is read twice.

**The other sweeps,** one run each on the new engine:

| Sweep | Trials | Time, s | CPU, s | Read, MiB | Peak memory, MiB |
| --- | --- | --- | --- | --- | --- |
| Hybrid walk-forward, delta sell, seconds first | 45 | 99.2 | 284 | 4,115 | 468 |
| Delta sell, minutes first | 8 | 7.2 | 12 | 344 | 416 |
| Delta sell, walk-forward 40 and 20, minutes first | 45 | 8.2 | 13 | 415 | 267 |
| Overnight from 15:00, over its stop, seconds first | 3 | 36.9 | 78 | 1,953 | 455 |
| Overnight from 15:00, over its stop, minutes first | 3 | 4.8 | 6 | 239 | 361 |
| Overnight from 15:00, walk-forward 40 and 20, seconds first | 20 | 137.8 | 242 | 7,316 | 477 |
| Positional, 4 days to 1 before expiry, over its stop, seconds first | 3 | 38.3 | 82 | 1,953 | 489 |
| `spike()` put over its threshold, seconds first | 3 | 311.8 | 944 | 1,961 | 453 |
| `spike()` put over its threshold, minutes first | 3 | 9.5 | 20 | 247 | 343 |
| `spike()` put over `spike()`'s days: 5, 10, 15, seconds first | 3 | 836.4 | 939 | 5,878 | 436 |
| `spike()` put over `spike()`'s days: 5, 10, 15, candles | 3 | 15.6 | 19 | 755 | 237 |
| `last_when()` over 5, 10 and 30 minutes, seconds first | 3 | 263.5 | 806 | 1,953 | 514 |
| `last_when()` over 5, 10 and 30 minutes, minutes first | 3 | 7.9 | 16 | 239 | 382 |
| RELIANCE cash against its future, seconds first | 3 | 274.2 | 333 | 17,428 | 204 |
| RELIANCE cash against its future, minutes first | 3 | 13.1 | 12 | 590 | 193 |
| RELIANCE cash alone, seconds first | 3 | 66.7 | 78 | 3,905 | 221 |
| Candles, delta sell, 2026-06-01 to 12-22 | 2 | 5.5 | 5 | 119 | 217 |
| Candles, delta sell, 2026-06-01 to 12-22 | 8 | 5.2 | 9 | 205 | 297 |
| Candles, delta sell, 2025-07-01 to 12-31 | 8 | 3.4 | 6 | 126 | 258 |
| Candles, delta sell, 2025 | 8 | 5.7 | 13 | 262 | 330 |
| Candle walk-forward, 40 and 20, 2025 | 90 | 9.8 | 18 | 390 | 279 |
| Candles, `spike()` put over its threshold, 2025 | 2 | 5.6 | 8 | 254 | 259 |
| Candles, `spike()` put over its threshold, 2025 | 8 | 9.5 | 19 | 387 | 329 |
| Candle walk-forward, overnight from 09:16, 2025 | 50 | 9.3 | 16 | 427 | 279 |
| Per second, delta sell, 2026-07-23 to 12-22 | 2 | 34.5 | 67 | 1,847 | 439 |
| Per second, delta sell, 2026-07-23 to 12-22 | 8 | 44.6 | 180 | 1,865 | 455 |
| Per-second walk-forward, overnight from 09:16, 2026-09-01 to 12-22 | 5 | 28.4 | 83 | 1,431 | 429 |
| Per-second walk-forward, overnight from 15:00, 2026-09-01 to 12-22 | 5 | 57.8 | 160 | 2,848 | 433 |
| Per second, overnight from 15:00, 2026-09-01 to 10-29 | 4 | 20.1 | 67 | 929 | 444 |
| Per second, overnight from 15:00, 2026-11-02 to 11-30 | 4 | 10.1 | 31 | 511 | 457 |

**Slower than before: a sweep over `spike()`'s days.** Each value now reads its own days, so each is a pass of its own, and the passes run one after another on one thread each.
- **Hybrid, 3 values:** 836 s, against 604 s for the engine before on 2 threads and 2 CPUs. The new one had 6 of each. It read the range three times (5.7 GiB).
- **Candles, a year, 3 values:** 15.6 s, against 6.1 s. In both comparisons the engine before ran second, so more of its files were already in memory.
- **Why it is right to pay on candles:** `088e10d1` fixes a trial that could read days its own run does not. On hybrid the engine before never shared them.
- **If it matters,** the passes could run side by side, one a thread.

The time per second is the strategies' own: the `spike()` and `last_when()` documents work out six averages at every second of 77 days, about 270 to 315 CPU seconds a trial.

## 5. What went wrong on the way

At 04:19 and 04:20 IST `beonedge` ran out of memory. A script of another check, run outside a container without a limit, had grown to about 9 GB. The kernel also killed `ssp-test-app` and `ssp-test-worker` at 04:19, and the engine before's container at 04:20. The live stack stayed up. Both test containers were started again at 04:21, the same version.

- **One job was cut off** on the test stack: the analysis of the per-second sweep of 8 trials (`01a2a516-045c-75b8-8fcb-09e6b67c477e`). The app dealt with it by itself. It found the lease had lapsed, queued the job for a second attempt (`last_reason` `lease_lapsed`, `attempts` 1), and it was done at 04:22:19.
- **In the engine before's container** a market scan was cut off, and was taken up again the same way.
- **Every sweep that ran between 04:14 and 04:25 was run again.** The tables hold only the second runs. The first ones had the same files.

## 6. Not compared

- The replay store: the test stack holds none, so every day per second came from the archive.
- Strategies on several timeframes or with a named VIX on real data. The unit tests compare those.
- A hold-out, and random sweeps: a hold-out is one run, and a random sweep runs the same engine over a drawn list.
- The case `088e10d1` fixes, a range that starts on a session which closes early with a gap later in an earlier day. No range here has one, so the two engines agree on the candle sweep over `spike()`'s days.
- A stock's cash against its future across a change of source: no real range has both (§3).
- The walk-forwards' trials against single runs, but for the intraday hybrid one, seconds first. Where a window drops trades there is no single run to compare with.
- More than 8 hybrid trials, and any count of threads but 6 on the stack and 2 in the container.
- The analyses, which the Python worker writes and this change does not touch.

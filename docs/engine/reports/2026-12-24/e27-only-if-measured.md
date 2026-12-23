# E27 T22 to T27: does the repeat still cost enough to build? (2026-12-24)

**Recommendation: build T23, close the other five.** A hybrid sweep reads the whole range again for every trial, takes about 3 times as long as it needs to, and uses more memory than a job is allowed. The other repeats cost milliseconds or a few seconds, or happen only in a kind of job nobody runs yet.

| Task | What it would remove | What the repeat costs today | Recommendation |
| --- | --- | --- | --- |
| **T23** hybrid trials grouped | each trial's own read of the range | 1,952 MiB read and 105 CPU s for each further trial, against 2 MiB and 20 CPU s per second; 1.7 GiB of memory against a budget of 1 GiB | **build** |
| T22 the profile survey folded | one extra read of the range per job | at most 4 s for a year of candles, once a job however many trials | close |
| T24 one folder listing per run | folder listings and headers read again | about 0.2 s of a 46 s run | close |
| T25 warm-up bars kept after a gap | days warmed again after a left-out day | nothing: no trusted index day is left out | close |
| T26 embargo reruns from a checkpoint | a second walk of each window | half of the job, but only when a position is open at a window's end; no such job had been run | close for now |
| T27 run files kept across requests | the same files read on each request | about 60 ms a request at most | close |

**What this records:** the re-measure that [E27](../../../plans/next/board/e27-read-once/README.md) asks for before T22 to T27, on `beonedge`'s test stack, release 1.6.0, 2026-12-24 from 00:50 to 01:32 IST. §4 also answers E24 T2, the memory of a candle sweep on 1 thread and on 6.

## 1. How it was measured

- **Machine:** `beonedge`, 4 cores and 8 threads, the test app limited to 6 CPUs and 6 GiB. `sweep_threads_candles` was 6 and `sweep_threads_seconds` 5.
- **Jobs** were queued one at a time through the app's own API (`ssp_test.sh drive … study`), with the queue empty. Each ran twice, and both figures are given.
- **Time** is `finished_at - started_at` in the jobs table. **CPU, bytes read and memory** are the `ssp-app` process's own: `/proc/<pid>/stat`, `rchar` in `/proc/<pid>/io` (which counts reads served from memory) and `RssAnon` in `/proc/<pid>/status`, sampled every 0.2 s from inside the container.
- **Memory** is given as the process's peak. The app already held 220 to 400 MiB before each job, since it keeps memory between jobs.
- **The sweeps' document** sells a call and a put chosen by delta on NIFTY, three lots, with 2 or 8 trials.

## 2. T23: hybrid sweeps

The hybrid range is 2026-06-01 to 12-22: 65 days on 1m candles, then 77 per second (the trials' own label). The other two are the same document on each data type alone.

| Sweep | Trials | Time, s | CPU, s | Read, MiB | Peak memory, MiB |
| --- | --- | --- | --- | --- | --- |
| Hybrid, 2026-06-01 to 12-22 | 2 | 53.8 / 44.6 | 142 / 129 | 3,904 / 3,905 | 965 / 974 |
| | 8 | 163.6 / 154.2 | 781 / 758 | 15,613 / 15,616 | **1,735 / 1,715** |
| Per second, 2026-07-23 to 12-22 | 2 | 43.7 / 36.2 | 75 / 69 | 1,845 / 1,845 | 510 / 610 |
| | 8 | 56.0 / 47.6 | 197 / 190 | 1,856 / 1,859 | 632 / 767 |
| 1m candles, 2026-06-01 to 12-22 | 2 | 3.8 / 3.8 | 3.8 / 3.9 | 117 / 118 | 382 / 462 |
| | 8 | 4.9 / 5.1 | 8.7 / 9.2 | 199 / 202 | 463 / 539 |

**What one more trial costs** (the 8-trial figure less the 2-trial one, over six trials):

| | Read, MiB | CPU, s |
| --- | --- | --- |
| Hybrid | 1,952 | 106 / 105 |
| Per second | 2 | 20 / 20 |
| Candles | 14 | 0.8 / 0.9 |

- **All of a hybrid trial's reading is reading again.** Eight trials read eight times what one does. Per second and on candles the trials share it.
- **About four fifths of its CPU is too.** Stepping the same trial costs about 21 CPU seconds on the two data types together; a hybrid trial costs 105. Part of that is six trials competing for four cores: with two at a time the figure is 65 to 71.
- **Time:** if grouped, 8 trials should take about what the two other sweeps take together, 53 to 61 s, against 154 to 164 s. That is an estimate from the table, not a measurement.
- **Memory is the stronger reason.** Each hybrid trial holds its own open days, so six at once took the app to 1.7 GiB. The job budget is 1,024 MiB (`builder_job_memory_mib`), and it is what the stack counts on when it decides whether another job fits. Two trials at once is the most that fits today (974 MiB).
- **How much it is used:** little so far. Before tonight the stack's database held 47 sweeps and walk-forwards since 2026-12-18, three of them hybrid, all from E8's check of each kind.

**Until T23 is built,** a hybrid sweep on the test stack should run with `sweep_threads_candles` at 2. The setting is shared with candle sweeps, which are fine at 6 (§4). Where the setting is unset, trials run one at a time ([sweeps](../../../manual/sweeps.md)); the live stack was not looked at.

## 3. The other five

**T22, a candle strategy that uses `spike()` or `iv_rank`, close.** Such a run reads its candles once for the minute profile and once to trade. The same put strategy over 2025, with `spike()` and with that condition taken out:

| | Time, s | CPU, s | Read, MiB |
| --- | --- | --- | --- |
| One run with `spike()` | 6.5 / 5.1 | 6.6 / 6.4 | 258 / 257 |
| One run without | 2.5 / 2.6 | 3.7 / 4.0 | 130 / 138 |
| 2 trials with `spike()` | 5.2 / 5.7 | 7.5 / 8.4 | 252 / 255 |
| 8 trials with `spike()` | 8.9 / 8.6 | 20.4 / 19.9 | 377 / 380 |

- The extra read costs at most 4 s and 3 CPU seconds a year of candles. That is an upper bound, because it includes working out each minute's IV, which T22 would still do, and the two strategies trade differently.
- A sweep pays it once, not once a trial: 8 trials read the range three times, once for the profile and twice for two groups of trials.
- T22 changes types that the per-second engine shares, for a few seconds a job.

**T24, one listing per run, close.**
- Listing NIFTY's archive folder (107 entries, with sizes) takes about 0.75 ms: `ls -lA` 200 times in the container averaged 1.45 ms, and `ls` with nothing to list 0.71 ms.
- A one-day run took 0.68 s (0.676, 0.667, 0.689). The same day with 28 left-out days before it, each listed and its header read, took 0.72 s (0.660, 0.788, 0.703). So a day costs about 1.4 ms.
- Together that is about 0.2 s over 78 days, where example A's run took 46 to 49 s ([c2-margin-run](c2-margin-run.md)).
- **Not measured:** the store half of T24, because the test stack holds no replay store (`/health` answers `store_days: null`). The plan puts it under a millisecond a source.
- If the memo of finished trials ([cache](../../../plans/next/board/e27-read-once/cache.md)) is ever built, it needs a listing and T24 comes back with it.

**T25, warm-up bars kept after a gap, close.** The plan builds it only if left-out days fall inside a range.
- They do not. In `source_days`, every index has all 78 days from 2026-09-01 to 12-23 accepted and trusted. The 144 untrusted index days all lie before them (2026-07-23 to 08-31), so there is nothing earlier to warm again.
- Of the 92 finished runs in the jobs table, none of the 22 per-second ones left a day out. Six candle runs did: two over a stock future with no file, four over six days of February 2019, one gap each, on candles, where a day opens in milliseconds.
- **Not measured:** warm-up days read through the store, for the same reason as T24.

**T26, embargo reruns, close for now.** A walk-forward walks a window a second time only when a trade is still open at the window's end. The strategy here sells a straddle at 15:00 and closes it at 09:20 the next day, per second, 4 trials, one window of 40 and 20 sessions:

| | Time, s | CPU, s | Read, MiB |
| --- | --- | --- | --- |
| The walk-forward | 67.2 / 63.4 | 171 / 166 | 2,842 / 2,845 |
| The same two ranges as plain sweeps, added up | 33.7 / 33.8 | 102 / 103 | 1,429 / 1,434 |

- The plain sweeps ran 4 trials over the 20 sessions where the walk-forward runs 1, so its own work is a little less than the second row.
- So the second walk is half of this job, about 30 s here, and would grow with the number of trials and windows.
- An intraday strategy never pays it, since its embargo is 0. The two walk-forwards on the stack before tonight were both intraday.
- A second overnight strategy, which enters at 09:16, had nothing open at a window's end and read its days once: 31.0 / 33.4 s and 1,424 MiB per second, 14.9 / 14.7 s for ten windows of 2025 on candles.
- T26 needs every trial's live state copied each day, which is new risk in the code that keeps a walk-forward honest. **Reopen it** when overnight or positional walk-forwards are really used and take minutes. That can come soon: on 1.6.0 an overnight strategy stops entering after the first entry it misses, and the fix is on its way (ENG-16).

**T27, run files kept across requests, close.** Six requests to each route of the result page, timed from inside the stack, without reading the answer's JSON:

| Route | A 78-day per-second run, ms | A run on 1m candles, 2019 to 2026, ms |
| --- | --- | --- |
| the run, metrics, trades, fills, events, slippage | 4 to 13 | 6 to 31 |
| daily | 6 to 10 | 30 to 57 |
| equity, one day of it | 6 to 14 | 56 to 66, and 120 the first time |
| **equity, as the page asks for it** | 7 to 11 | **2,407 to 3,066** |

- Reading is not what makes the last figure slow. One day's equity reads the same file whole in about 60 ms. The rest is building an answer of **90 MiB** (before compression), one point a minute for seven years. Keeping the file in memory would save 60 ms of about 2.7 s.
- **A separate finding, not T27's:** the page asks for that whole curve each time such a run is opened. Only a view with no slippage percentage gets it; any other gets one point a day, as the 78-day run here did (3 KiB). Fewer points for a long range would fix it. It needs its own task.

## 4. E24 T2: a candle sweep on 1 thread and on 6

The same 8 trials on 1m candles, 2025-01-01 to 12-31, with `sweep_threads_candles` set through the admin route:

| Threads | Time, s | CPU, s | Read, MiB | Peak memory, MiB | Of it, the job's |
| --- | --- | --- | --- | --- | --- |
| 1 | 10.5 / 9.0 | 14.0 / 13.5 | 370 / 380 | 434 / 450 | 203 / 201 |
| 6 | 5.8 / 6.1 | 12.6 / 12.8 | 251 / 255 | 436 / 461 | 187 / 213 |

**Six threads take no more memory than one.** Since E27 the trials share their open days, and even one thread steps three trials together, against six.

**How many threads fit:**
- **Cores:** 6. The app cuts the setting to the CPUs it has, and it has 6.
- **Memory:** more than 6. The largest candle sweep measured, 216 trials over seven years on 6 threads, peaked at 650 MiB, and a pass of 6 of its trials at 672 at the most ([e27-read-once](../2026-12-23/e27-read-once.md) §5). Each further trial added at most 81 MiB there, so about 10 would stay inside 1,024 MiB. The 6 GiB limit is far off for one job.
- **So 6 is right for candle sweeps, and the cores set it.** It is too many for hybrid ones until T23 is built: 2 fit the budget (§2).

The setting was put back to 6, and the route reads 6.

## 5. Not measured

- Hybrid sweeps larger than 8 trials, and hybrid runs that prefer minutes.
- What T23 would really save: §2's time is an estimate from the two other data types.
- T24's and T25's store halves, and anything on the live stack.
- T22 on bars longer than 1m, and T26 on candles with a trade open at the window's end. An overnight strategy that enters at 15:00 on candles failed in E8's check with "the day holds the price column it is asked for", so it was not queued again.

# I/O audit: duplicate reads and redundant writes (2026-12-21)

Status: audit only, read from `main` at `c19568b` (engine 1.4.1) and re-checked against `890d139` (engine 1.5.0) the same day (section 12). No code was changed, built or timed. Fixes below are proposals for the operator and the local agents to review before any build. **Built since:** the [E27 read-once plan](../../../plans/next/board/e27-read-once/README.md) turned these findings into tasks; T1 to T21 are on `claude/strategy-space-work` at `52ac513` (2026-12-22), and T22 to T27 wait for the re-measure.

**The answer.** Yes, the same files are read more than once. The biggest waste is in **sweeps**: each wave of per-second trials, and each single trial on candles, decodes every day of the range again. In a **single run**, a candle chain day is decoded three times, a matrix day twice, and in `ssp-app check run` one NIFTY chain file is opened five times (two full decodes and three header reads), which is most likely what showed up in testing. Every fix below keeps the results the same; the first five remove most of the repeated decode time.

**Memory (section 8).** Most fixes keep nothing new in RAM: they reuse data that is already open at that moment, or they read less, so peak memory stays the same or drops. Only four need a limit: a results cache in the app, holding several decoded days at once, running every sweep trial over one day without writing finished rows out, and per-day checkpoints for walk-forward. Section 8 gives the safe way to do each inside the 384 MiB a backtest job has today.

**Postgres and IV (sections 9 and 10).** Caching market data in Postgres would be slower than the files and far too large for its 1 GiB container; the replay store is already the right on-disk cache for per-second days. IV and Greeks are cheap to work out (0.35 µs an IV solve, measured), so storing them is not worth it; only candle sweep trials should share them per day, as per-second waves already do.

Cost figures come from the repo's own measurements:

- Index chain day: about 26 MB compressed, 585 MB raw, about 0.3 s to decompress on one core ([replay-store-plan](../../../market_data/completed/replay-store/replay-store-plan.md) §2); a full NIFTY day open with decode about 0.43 s (27.3 s for 63 days, [d62-after-fixes](../2026-12-03/d62-after-fixes.md)).
- STOCKS matrix day: 213 MB compressed, 5.83 GB raw, about 2.5 s to decompress; INDICES_FnO 191 MB raw (A1/B1 surveys).
- Candle files: `check candles` on NIFTY decoded 8,597 files (3.63 GB) in 147.9 s, about 17 ms a file under load ([candle-replay](../../../market_data/reports/2026-12-08/candle-replay.md)). A single CHAIN candle day was never measured; 5 to 20 ms is an estimate.
- Feed: one instrument's day from the archive 874 to 1,348 ms ([b10-feed](../../../market_data/reports/2026-11-04/b10-feed.md)).
- Header reads, folder listings and small JSON reads are estimates (about 1 ms or less each); nothing measures them.

## 1. Ranked fixes

Ranked by time saved on a typical job. "Blast radius" is how much code and how many tests the change touches.

| # | What is read again | Where | How often | Time it costs | Fix (same results) | Blast radius |
|---|---|---|---|---|---|---|
| 1 | Every day of the range, per sweep wave (per-second) | `backtest/trials.rs:116` calls `simulate_wave` once per wave | waves = ⌈T / wave size⌉; wave size = 64 MiB (`WAVE_BUDGET_BYTES`) ÷ days × (fills a day + 1) × 1 KiB (`trials.rs:15-49`); 4 legs, no re-entry, 250 days gives 29 trials a wave | 200 trials, 250 days: 7 waves, so 6 extra passes × 250 × 0.43 s ≈ 11 min (corrected 2026-12-21 from 18 min, which assumed fewer trials a wave) | Short term: measure the real per-trial state and raise the wave budget or tighten `STATE_ROW_BYTES`. Long term: loop days outside, open each day once and step every trial on it | Medium to high |
| 2 | Every day of the range, per candle trial | `backtest/candle_trials.rs:126`, again per embargo pass at `:131`; since 1.5.0 each trial also re-reads every earlier session's `1MIN/INDEX` spot file for daily bars (`candle_run.rs:309` → `candles/daily.rs`) | T trials × (survey + Clock + fill reads + daily spots) × D days | 100 trials over 500 days ≈ 25 to 40 min, against seconds if shared | Run candle trials in waves like the per-second path (`walk_wave` with document slices), grouping trials by `PathSource` settings; read Dhan ticks once per sweep (`Arc`); re-simulate only trials an embargo changes | Medium to high |
| 3 | Each candle run day's chain file, three times | survey `backtest/candle.rs:164`, Clock `candles/path_source.rs:302`, fill candles `backtest/candle_fills.rs:46`; stocks the same for EQUITY, futures and chain (`candle_stock.rs:191,194`, `stock_source.rs`, `candle_fills_stock.rs:39,42`) | 3 × D per run (plus `built_bars` each time for bars other than 1m) | 2 × D extra decodes, about 15 s over 500 days; more for stocks, since EQUITY holds every stock | (a) take each fill's candle while the day is open in the walk; (b) with no indicator profile, drop the survey and take expiries and bars from the Clock's day, refused opens becoming left-out days through `LeftOut::of_failed_open`; (c) with a profile, hand the survey's decoded day to the Clock through a one-day `Arc<ChainDay>` | Medium |
| 4 | Every matrix day, decoded twice | `archive/matrix/plan.rs:79` `scan_matrix_day`, then `build` (`:36-58`); also on the store fallback (`store/day_source.rs:126,153`), warm-ups and windows | per day × matrix source | STOCKS +2.5 s a day (5 s instead of 2.5 s); INDICES_FnO about +0.06 to 0.1 s | Do what the chain's `once.rs` does: a run asks for one symbol (`backtest/matrix.rs:211`), so project its cells during the scan and build in one pass; keep plan + build only when the projection would go over budget | Low to medium |
| 5 | `check run` decodes every run day twice | `ssp-app/src/check_run_source.rs:129` `scan_where` (full decode, also every INDICES_FnO day of the range for an index strategy), then the run's own open | N days per `check run` | About the whole run's decode time again (A7: 18.6 s for 41 days), plus a header read of every day of every underlying (`check_run_source.rs:94`) | Keep scan records keyed by segment path + size + mtime (the store's `verify_stat` check) so the CLI reuses them as the server reuses `source_days`; scan the matrix only when `matrix::source_kind(document)` is `Some`; limit `index_days` to the traded underlying and range | Low (CLI only) |
| 6 | NIFTY's chain decoded twice a day for NIFTY strategies with no option legs that still read the chain (spot breakout, expressions, futures legs) | `backtest/days.rs:121` passes `own_chain = trades_options(document)`, so `VixSource` opens NIFTY again (`vix.rs:51-67`); same rule in `named_sources` (`expressions.rs:297`) | per day | +0.3 to 0.43 s a day | Pass "the run's sources hold this chain" (`index && reads_chain(document)`); `VixDay::Sources` already reads VIX from `day.chain()` | Low |
| 7 | Earlier run days reopened for warm-up after a gap | `runner.rs:87,126` reset `warmed`; `walk.rs:247-248` reruns `warm::walk` over dates just walked; on the first day the warm-up and `warm_windows` (`window.rs:86`) open the same days | K × (1 + left-out days + source switches) | K × 0.43 s per gap | Keep the tracked bars of the last K days in a small ring and seed from it; share one `Arc<SourceDays>` between the window read and the first warm-up | Medium |
| 8 | Walk-forward windows and embargo reruns | `jobs/walk_forward.rs:79-128`; anchored windows re-read days [0, b_k) each window; `purge.rs:90-115` re-simulates whole ranges | Σ windows in-sample × waves + reruns | Large on long anchored walks | Rerun only from `first_decision`, from a day-start checkpoint; sharing windows is a design change, flagged only | High |
| 9 | Market scan: NIFTY's whole day opened once per other underlying for VIX, and the market and minutes parquet rewritten per source-day | `market_table/rows.rs:213`; `rows.rs:250,262` from `jobs/market.rs:199-204` | (1 + other underlyings) NIFTY opens a date; parquet rewrite O(N²) on a first scan | About 0.5 to 1 s per extra NIFTY open | Group by date and open NIFTY once; collect rows and merge once per underlying or per chunk of dates | Medium |
| 10 | Feed candles: one walk per instrument per day; streams re-read the day per page | `feed/candles.rs:139-158` (and `days()` per instrument); `feed/stream.rs:53` per 1 MiB page, cursor restarts (`cursor.rs:70`) | K × D walks; pages × day | 20 instruments × 31 days ≈ 13 min against about 45 s grouped | Group by origin: one `days()` and one `read()` per day for every instrument of that origin; keep axes and cursor across a stream's pages; dedupe origins in `stream.rs:220` | Medium (feed only) |
| 11 | Per-second headers and folder listings repeated | `session.rs:34,47`, `expressions.rs:68,75`, `matrix.rs:273` each list every underlying folder per wave; `chain_day_files`/`matrix_day_files` list a whole folder per day per source (`archive/plan.rs:63`, `matrix/plan.rs:67`), again in the store's `verify_segment_set` and `run_source.rs:34,39` | about N × sources × 1 to 3 listings of ~70 entries, plus N + earlier days of headers | Seconds per run, estimated | List once per run into a date → files map shared by `RunSource`, `DaySource`, the store check and windows; carry the catalogue's `IndexDay`s in `RunInput` and derive warm dates from them | Medium |
| 12 | Candle catalogue re-reads chain headers | `catalogue/candles.rs:123` from submit (`run_setup.rs:197`), job (`builder_work.rs:113,149`) and each sweep wave or window (`sweep_source.rs:93,107`) | D headers × at least 2 builds | About 2,000 header opens for NIFTY's whole range | Back `CandleInputs` with the existing `ChainExpiries` cache, keyed by place + mtime + size, and reuse it in the survey | Low |
| 13 | Run page: each route re-opens the run's files | `ssp-app/src/http/results.rs`, `unknowns.rs`, `equity.rs`, `breakdown.rs`, `slippage.rs` | per Overview load: `fills.parquet` 5×, `run.json` 3×, view `daily.parquet` 3×, view `trades.parquet` 2×, `events.parquet` 2 to 3×; each Trades page reads `run.json` twice (`results.rs:239,245`); `/compare` reads view daily twice per run (`compare.rs:132-134`) | Milliseconds per read, growing with fills | Run folders never change after their rename, so: (a) a per-request `RunFiles` with one `OnceCell` per file; (b) a process cache of parsed tables keyed by path + mtime + length, bounded under the app's memory budget | Medium |
| 14 | `manifest.json` and `report.json` read again for every figure and table | `http/analyses.rs:100-103` | (2 + figures + tables) × 2 JSON reads per analysis page | Small each, `report.json` is the largest JSON on the page | Check names against `row.summary` (already holds figures and tables); read `report.json` only for `/report` | Low |
| 15 | Store metadata per source of the same day | `store/day_source.rs:28-41` → `catalog.rs:112,128`; `budget.rs:26` opens `day.json` again; `Pin::touch` (`budget.rs:38`) per source | S sources × N days | Sub-millisecond each | Read `manifest.json` once per run and the day manifest once per date; touch once per date | Low |
| 16 | Candle replay with a strategy reads its day three times | `candle_open.rs:158`, `attach_candles.rs:148` survey, `candle_replay.rs:76` | per replay open | About 3 × a candle day, plus every timeframe tree listed | Build `MinuteDay` from the `ChainDay` already decoded; list only 1MIN and the bar's timeframe | Low |
| 17 | Stock price lookups re-read EQUITY per order | `book.rs:195` → `ticks.rs:230` → `stock_price.rs:54,64`, eager even where `floor` (`ticks.rs:271`) discards it | per order with no spot, walking back days | One EQUITY decode per such order | Compute lazily, only for an option with no tick; memoize one closes vector per date | Low |

Smaller ones, each cheap to fix:

- **Attribution reads `run.json` twice:** `exposure/stored.rs:53`, then `exposure/held_on/run.rs:28`. Pass the record in.
- **Margin reads the run's `trades.parquet` and throws it away:** `margin/stored.rs:13-16`. Split `StoredView::read`.
- **Sweep validation reads each trial's view `daily.parquet` once per walk-forward window:** `jobs/sweep_validation.rs:96-149`, about W × N reads for N. Read each path once into a map before the loop.
- **Python child reads `job.json` twice:** `child.py:259`, then `:203`. Read the bytes once, hash and parse them.
- **Sweep worker reads the CSCV and CPCV tables twice:** `sweep_inputs.py:105`, then `:111`. Keep the bytes.
- **`check run` reads back what it just wrote, even without an adjustment:** `check_run.rs:162,166`, `check_run_files.rs:38-44`. Move `Files::read` inside the adjustment branch.
- **Stored-plan fallback decodes twice:** `store/day_source.rs:99` uses `plan_day`; `open_day` with the budget does it in one pass.
- **Candle folder walks:** `candle_days` walks 1MIN two or three times and lists seven missing timeframe folders (`candles/calendar.rs:274`); `futures_place` probes up to two files twice (`stock_source.rs:150`).
- **Catalogue rebuild after each scan** re-reads every archive header (`catalogue.rs:68`) and every stock folder (`:77-78`). Carry the last build's headers and re-read only new or changed days.

## 2. One chain file in one `check run`

The trace for a NIFTY options strategy with a warm-up and no store:

1. Header read by `index_days` (`check_run_source.rs:94` → `calendar/days.rs:80-82`), for every day of every underlying.
2. Full decode by `scan_where` (`check_run_source.rs:129`).
3. Header read by `run_days` (`backtest/session.rs:47`).
4. Header read by `chain_dates` for the warm-up (`backtest/expressions.rs:75`).
5. Full decode by the run (`clock/sources.rs:203` → `archive/once.rs:41`).
6. A sixth open when the day falls in a warm-up walk after a gap (item 7 above).

On the server's builder job, opens 1 and 2 go away (the catalogue is in memory and scan rows come from the database); 3 to 5 stay. Items 5, 7 and 11 above remove 2 to 4.

## 3. Redundant writes

- **`metrics.json` written twice per run and per trial** with the same content: run root (`backtest/write.rs:75`, `:34` for a trial) and the base view (`:45`). Rust reads the root copy, Python the view's. Writing only the view copy and reading it everywhere (falling back to the root for old runs, as `keep_metrics` already does) saves N files and fsyncs per sweep. Check `tests/integration/app/run_views.rs`, `stored_metrics.rs`, `sweep_job.rs` and the worker before changing.
- **The view copied into each market read's folder:** `exposure/step.rs:72-74` copies `view.json`, `daily.parquet` and `trades.parquet`, the worker reads them and the supervisor deletes them. Use `fs::hard_link` with a copy fallback.
- **`summary.parquet` and `validation.json` written twice** (`sweep_files.rs:89-90`, `sweep_validation.rs:183-184`). `data-model.md:527` documents this as deliberate; hard links keep both paths.
- **Market and minutes parquet rewritten per source-day** (item 9).
- **`Pin::touch` sets `day.json`'s mtime once per stored source per day** (item 15).
- **`restamp::stamped` opens its file twice** (`results/restamp.rs:28-31`), only in `fresh_start`.

## 4. Decisions for the operator

- **The supervisor re-reads and re-validates every figure the child wrote** (`supervisor.py:323` → `report.py:107-115`), although the child validated each one (`report.py:87`). It runs on the supervisor's tick, so it delays claims and lease renewals. It is a trust boundary: a hash sidecar or moving the check off the tick keeps the behaviour; dropping it changes it.
- **Sweep shape (items 1, 2 and 8):** raising the wave budget is a tuning knob, but the current plus prefetched day can take 2 × 160 MiB of a 384 MiB job, so it needs a measurement first. Looping days outside trials is the real fix and a larger change.
- **`metrics.json` single copy:** only if nothing outside the repo reads the root copy.

## 5. Checked and not duplicates

- The A7 second pass that reopened each run day to find the largest (17.96 s of 36.6 s) is gone: `walk.rs:236` tracks it during the walk.
- Threads never open files: `threads.rs:6` shares one `Arc<SourceDays>`, and window leaders share one read per date (`window.rs:91-105`).
- Clock prefetch always opens the next requested date, and a prefetch is dropped only on stop (`clock/opening.rs:60-70`).
- Single-segment chain days decode once (`once.rs`); multi-segment index days are only NIFTY and FINNIFTY 2026-08-31.
- A stored chain reads LTP once (`store/read_chain.rs:156-165`); `keys.bin`, `grid.bin`, `ts_ms.col` are read once per source-day.
- For BANKNIFTY, SENSEX and the others VIX comes from NIFTY's chain on purpose (CANONICAL_SOURCE), and daily rows need it (`finish.rs:44,115`); with the store it reads only the spot and VIX lanes.
- Admin, market and minute rows and rates load once per job and are shared by sweep waves (`sweep.rs:278`).
- Core writes the base view and its metrics once with no read-back; `PartialFolder::finish` opens files only to fsync them.
- The UI sends each request once (`readsOnce.spec.ts`, at most 32); the repeats are on the server.
- Each Python input is read once into bytes for both hash and parse, and analyses share one in-memory `View`.
- `check candles` reads each file once; a replay serves steps from the in-memory day.

## 6. Tests and journeys each fix touches

- **1, 8:** `tests/unit/core/backtest/trials.rs`, `threads.rs`, `determinism.rs`, `purge.rs`; `tests/integration/app/sweep_job.rs`, `sweep_trials.rs`, `walk_forward.rs`, `walk_forward_held.rs`, `runs_hybrid_sweeps.rs`; journey `ui/tests/e2e/sweepSetup.spec.ts`.
- **2:** `tests/unit/core/backtest/candle_trials.rs`, `hybrid_trials.rs`, `hybrid_stock_trials.rs`; `tests/integration/app/runs_ohlc_sweeps.rs`, `runs_hybrid_sweeps.rs`; `sweepSetup.spec.ts`.
- **3:** `ohlc_files.rs`, `ohlc_bars.rs`, `ohlc_bar_reads.rs`, `ohlc_vwap.rs`, `ohlc_holds.rs`, `golden_candles.rs`, `golden_hybrid.rs`, `ohlc_stocks.rs`, `ohlc_stock_bars.rs`, `candles/path_source.rs`; integration `runs_ohlc*.rs`, `runs_hybrid*.rs`, `check_run_ohlc.rs`.
- **4:** `tests/unit/core/archive/matrix/plan.rs`, `day.rs`; `backtest/golden_matrix.rs`, `matrix*.rs`, `named_reads.rs`; `store/day_source.rs`.
- **5:** `tests/integration/app/check_run.rs`, `check_run_ohlc.rs`, `check_store.rs`; `tests/unit/core/calendar/days.rs`.
- **6:** `backtest/vix.rs`, `named_reads.rs`, `filters.rs`, `golden_seconds.rs`, `hybrid.rs`.
- **7:** `backtest/warm.rs`, `warm_report.rs`, `lost_day.rs`, `prior_range.rs`, `breakout.rs`, `usable_days.rs`, `hybrid_seam.rs`.
- **9:** `tests/unit/app/jobs/market.rs`, `tests/unit/core/market_table/rows.rs`, `tests/integration/app/market_scan.rs`, `scan_memory.rs`.
- **10:** `tests/unit/core/feed/candles.rs`, `tests/unit/feed/routes_candles.rs`, `stream.rs`, `tests/integration/feed/`, `feed_memory/main.rs`.
- **11, 15:** `archive/layout.rs`, `clock/sources.rs`, `backtest/prefetch.rs`, `store/catalog.rs`, `store/day_source.rs`, `store/budget.rs`, `backtest/usable_days.rs`, `day_failures.rs`.
- **12:** `tests/unit/core/catalogue/candles.rs`, `tests/unit/app/http/run_ohlc.rs`, `chain_expiries.rs`, `tests/integration/app/runs_ohlc_refused.rs`.
- **13, 14:** `tests/integration/app/results.rs`, `results_arrow.rs`, `runs_reads.rs`, `run_unknowns.rs`, `run_views.rs`, `positions.rs`, `run_slippage.rs`, `analyses_compare.rs`, `analyses.rs`, `analyses_list.rs`; journeys `readsOnce.spec.ts`, `steady.spec.ts`, `charts.spec.ts`.
- **16:** `ohlc_replay.rs`, `ohlc_stock_replay.rs`, `golden_candle_replay.rs`, `candles/replay_day.rs`, `tests/integration/app/replays.rs`; journeys `candleDay.spec.ts`, `replay*.spec.ts`.
- **17:** `ohlc_stock_candles.rs`, `ohlc_stock_volume.rs`, `candles/stock_price.rs`, `tests/integration/app/runs_hybrid_stock.rs`.
- Whole run path: journeys `journey.spec.ts` and `simulator.spec.ts`.

A test that proves each fix: a `cfg(test)` open counter in `candles/read.rs::first_record` and in the archive's segment opener, asserting one open per (file, run) on the fixture runs. Written first, it fails today on items 3, 4, 5 and 6.

## 7. To measure before building

- One heavy per-second backtest and one candle backtest on `beonedge`, timed before and after, with opens per file counted (`strace -c -e openat` or the counter above).
- A single CHAIN candle day's decode time and an EQUITY candle file's size and decode time (never measured).
- The real per-trial state of a sweep wave, before touching `WAVE_BUDGET_BYTES`.

## 8. Memory: what each fix costs in RAM

Asked by the operator, 2026-12-21: if a file is read once and kept, it stays in RAM instead of being dropped, so would the fixes spike memory or blow it up?

**Short answer.** Most fixes keep nothing new. They reuse something already open at that moment, or read less, so peak memory stays as it is today or drops. Four of them could raise memory and need a limit (8.4). The rule that keeps the rest safe: **no fix keeps a decoded day after the walk has finished with it.** Days are still loaded, shared while they are in use, and dropped, exactly as now.

Nothing here was measured; the build was not run. Sizes come from the repo's own measured numbers (cited) and from struct layouts, and are marked as estimates.

### 8.1 The limits today

| Limit | Value | Where |
| --- | --- | --- |
| `beonedge` | 8 cores, 14.9 GiB RAM, 3 GiB swap, shared with the live trading stack and the capture | [containers-and-deployment](../../../manual/containers-and-deployment.md) |
| Live stack, all containers | 9.25 GiB: `ssp-app` 3 GiB, `ssp-worker` 5 GiB, `ssp-postgres` 1 GiB, `ssp-feed` 256 MiB | DEP-6 |
| A backtest job (run, sweep, walk-forward) | 384 MiB: two open days of at most 160 MiB each (the day and the prefetched next one) plus 64 MiB for everything else, including a sweep wave's trial state | [simulator](../../next/simulator.md) "Memory", `config/resources.rs` |
| Backtest jobs at once | 4: (3,072 − 96 − 96 − 384 pool − 6 replays × 160) ÷ 384 | `config/resources.rs:14-22` |
| A replay | 160 MiB | same |
| An analysis child | 2,048 MiB, two at once in the worker | same |
| Measured: largest NIFTY chain day with all 14 columns | 117.9 MiB held; `check run` peak (`VmHWM`) 176.3 MiB | D5 in [simulator](../../next/simulator.md) |
| Measured on the test stack, 2026-12-19 (1.4.1, mimalloc) | a whole candle sweep on 6 threads peaked at 688 MiB, a per-second sweep on 5 threads at 540 MiB; the test stack's builder budget is set to 1,024 MiB from this (DEP-20, `0ffacca`) | [test-stack](../../../manual/test-stack.md) |

So a heavy NIFTY job sits at about 2 × 118 + 64 + process ≈ 330 MiB of its 384 MiB worst case. There is about 50 MiB of headroom inside a job, and no spare budget in `ssp-app` outside the jobs. Sweeps on several threads already go past 384 MiB: the test stack measured 540 and 688 MiB, which is why it now reserves 1,024 MiB a builder job. The live stack keeps the fixed 384 MiB figure in `config/resources.rs`. So any fix that adds memory to a sweep must be measured on the test stack against 1,024 MiB, and against the live stack's caps before it goes live.

**On "Rust frees it when it is dropped".** That is right, and the fixes keep that pattern. Two details matter. First, what the container is judged on is the peak (`VmHWM`), not the average, so a re-read that allocates and frees again does not raise the peak; it costs CPU, not RAM. Second, the compressed files are already kept by the Linux page cache after the first read, so the second read rarely touches the disk; the time goes on zstd decompression and building columns. That is why caching decoded days looks tempting, and why it is the one thing to avoid: a decoded day is 90 to 131 MiB, against 26 MB compressed.

**Why a day cache does not help sweeps.** A sweep wave walks every day of the range in order, then the next wave walks them all again. A cache smaller than the whole range (250 days × ~118 MiB ≈ 29 GiB) gets no hits on a sequential scan: each day is pushed out before the next wave comes back to it. The fix for sweeps is to change the order (each day opened once for all trials), not to cache.

**On mmap.** The archive and candle files are zstd-compressed, so mapping them saves nothing: every reader still decompresses into its own buffers. mmap only helps uncompressed files, and none on the hot path is.

### 8.2 Memory per fix

"Peak" compares the fix with today. Sizes marked ≈ are estimates.

| # | What the fix keeps | How long | Size | Peak vs today | Verdict |
| --- | --- | --- | --- | --- | --- |
| 1 | Short term (raise the wave budget): more trial state per wave. Long term (days outside trials): one day shared by all trials, plus every trial's open state | the wave / the whole sweep | today 64 MiB of state; all 200 trials of a 4-leg, 250-day sweep keeping every row in memory ≈ 200 × 2.2 MiB = 440 MiB | Short term: up by whatever the budget is raised. Long term: same as today **only if** finished rows are written out per day | **Needs a cap** (8.4) |
| 2 | One candle day shared by a wave of candle trials | one day | candle CHAIN day ≈ 2 to 15 MiB decoded (≈ 375 one-minute frames × strikes × 200 bytes, `candles/chain.rs`, `frame.rs`) | Up a little: trial state now in waves under the same 64 MiB rule; the day is far smaller than a per-second day | Safe with the existing wave budget. Share Dhan ticks per date, not for the whole sweep |
| 3 | (a) a fill's candle taken while the day is open: a few numbers per fill. (b) no survey: nothing. (c) survey hand-off | (a) the run; (c) see verdict | (a) bytes per fill | (a), (b) same or lower. (c) the survey walks **all** days before the Clock starts, so handing its days on means holding every candle day of the range (≈ 500 × 10 MiB = 5 GiB) | (a), (b) **safe**. (c) **only** if the survey is folded into the walk (load, use, drop each day); never as a hand-off across the range |
| 4 | Matrix symbol projected during the scan | one day | same cells `build` keeps today | Same; the over-budget path stays as plan + build | Safe |
| 5 | Scan records on disk for `check run` | on disk | KB per source-day | Lower (no second decode, matrix scanned only when needed) | Safe |
| 6 | VIX read from the NIFTY day already open | one day | nothing new | **Lower**: today a second NIFTY day is open beside the run's day | Safe |
| 7 | A ring of the last K days' tracked bars, per series and timeframe | K days | ≈ 375 one-minute bars × 5 numbers × 8 bytes ≈ 15 KB a series-day; K × series is well under 1 MiB | Same: bars instead of reopening whole days | Safe. Share the window's `Arc<SourceDays>` with the first warm-up only while both use it at the same moment, never kept for later |
| 8 | Day-start checkpoints of each trial | per trial per day | trial state × days × trials: can pass the 64 MiB quickly | Up | **Needs a cap** (8.4) |
| 9 | NIFTY's VIX series per date, shared by the other underlyings; scan rows collected before one merge | one date; one chunk | VIX ≈ 22,500 seconds × 8 bytes ≈ 180 KB; minute rows ≈ 37 KB a day | Lower: NIFTY opened once a date | Safe if merged per chunk of dates (for example 30), not the whole history at once |
| 10 | Grouped feed read: one day's walk for every instrument of an origin; a stream's cursor kept across pages | one day; the stream | same output rows as today; a kept zstd window ≈ 2 to 8 MiB per open stream | Same for grouped reads; up by one cursor per open stream | Safe, with a cap on streams open at once inside the feed's 256 MiB |
| 11 | A date → files map and the catalogue's day headers | the run | well under 1 MiB (≈ 70 files × a few folders, headers a few KB each) | Same | Safe |
| 12 | Chain expiries per candle file, in the existing `ChainExpiries` cache | the app's life | ≈ 2,000 NIFTY + 800 SENSEX entries × ~100 bytes ≈ 0.3 MiB | Same | Safe; key by path + mtime + size |
| 13 | (a) each run file once per request. (b) parsed run files kept across requests | (a) one request; (b) the app's life | (a) nothing new; (b) a large run's fills, trades and daily tables, several MiB each | (a) same. (b) up, inside `ssp-app`'s 3 GiB, which has no spare budget | (a) **safe**. (b) **needs a cap** (8.4) |
| 14 | Nothing: names checked against the database row | none | none | Same | Safe |
| 15 | `manifest.json` once per run, each day's manifest once per date | run / day | KB | Same | Safe |
| 16 | The replay's decoded day reused for its strategy | the replay | the same day, once instead of twice | Lower | Safe |
| 17 | One stock's closes for a date | the order's date | ≈ 375 × 8 bytes = 3 KB; never the whole EQUITY day | Same | Safe |
| Small ones | Python: `job.json` bytes, CSCV/CPCV bytes until parsed; Rust: run record passed to attribution; trades passed to margin; each trial's daily series kept for validation | the job | KB to a few MiB; validation ≈ 250 × 16 bytes ≈ 4 KB a trial, 20 MiB for 5,000 trials (the code already holds a scope's "others" together) | Same or lower | Safe |
| Writes | Hard links instead of copies; one `metrics.json` | on disk | none in RAM | Same | Safe |

### 8.3 Safe to build as they are

1, 2 and 13 aside, every fix above keeps peak memory the same or lowers it: 3(a), 3(b), 4, 5, 6, 7, 9 (chunked), 10 (stream cap), 11, 12, 14 to 17, the small ones and the writes. Three of them **lower** the peak: 6 (no second NIFTY day open beside the run's), 5 and 16 (one decode where there were two).

### 8.4 The four that need a limit, and the safe way to do each

**Sweep waves (1, and 2 for candles).**
- Raising `WAVE_BUDGET_BYTES` takes RAM from a job that has about 50 MiB of headroom on a heavy NIFTY day. Raising the job's 384 MiB instead lowers the number of jobs at once (at 512 MiB, 3 instead of 4), because `ssp-app` stays at 3 GiB.
- The safe first step costs no RAM: measure a trial's real state. `STATE_ROW_BYTES` is a flat 1 KiB a fill-row estimate. If the real figure is smaller, the same 64 MiB fits more trials a wave and there are fewer passes.
- The real fix: open each day once and step every trial on it, **and** write each trial's finished rows out at the end of each day. Then a trial keeps only its open positions and indicator state in RAM, not a year of rows. Keep waves, but size them by that live state, still inside 64 MiB. Peak stays at two days plus 64 MiB, as now. Without the per-day write-out, 200 trials would need about 440 MiB of rows and would break the job's cap.
- Per-second indicator windows can be large per trial (a day of seconds is 22,500 values, ≈ 180 KB a series), so this live state must be measured before choosing the wave size.

**Walk-forward checkpoints (8).** Do not keep a checkpoint for every trial and every day. Keep at most one per trial, at the point an embargo rerun starts, and count it in the 64 MiB. If that does not fit, keep today's full rerun: it costs time, not memory.

**Results cache in the app (13b).** Build the per-request read (13a) first; it needs no memory. Add a cache across requests only with a byte limit (for example 32 to 64 MiB, LRU, keyed by path + mtime + size) and the same amount taken out of another line in `config/resources.rs`, so `max_builder_jobs` still adds up.

**Survey hand-off (3c).** Never hold decoded candle days across the range. Fold the survey into the walk so each day is loaded, used and dropped once.

### 8.5 To measure before building

- `VmHWM` of one heavy NIFTY run, one SENSEX run and one STOCKS matrix run on `beonedge`, before and after each change (`check run` already prints it).
- A sweep trial's real live state with all rows kept and with rows written per day, on a 4-leg strategy over 250 days, before choosing a wave size.
- A CHAIN candle day's decoded size (the 2 to 15 MiB here is from the struct layout, never measured).
- A job's peak while a second job and a replay run beside it, to confirm the 4-job sum still holds on the live caps.

## 9. Caching in Postgres across runs, sweeps and strategies

Asked by the operator, 2026-12-21: could the decoded data be cached in the Postgres database, so runs, sweeps and different strategies don't read and decode the files every time?

**Short answer.** No for market data: Postgres would be slower than the files and would put hundreds of gigabytes into a 1 GiB database container. The repo already has the right on-disk cache for per-second days, the replay store. Postgres fits only small things: the summaries it already holds, and possibly one table that remembers finished trial results so an identical trial is not run twice.

### 9.1 What the time actually goes on

- A per-second NIFTY day: 26 MB compressed becomes 90 to 131 MiB of columns. Opening it from the archive takes about 0.43 s (0.64 s measured on a first replay); from the replay store, 0.285 s ([b2-store](../../../market_data/reports/2026-11-04/b2-store.md)). The page cache already keeps the compressed files, so this is CPU work (decompress and build columns), not disk.
- A candle CHAIN day: about 17 ms a file under load, a few MiB decoded.
- The big waste is the repeats of section 1, not one read being slow.

### 9.2 Options compared

| Option | What it holds | Speed for one NIFTY day | Size | Fits the box | Verdict |
| --- | --- | --- | --- | --- | --- |
| Postgres, decoded day columns as `bytea` | 90 to 131 MiB a day | Estimate 0.3 to 0.6 s just to move the bytes out over the socket (binary `COPY` at a few hundred MB/s), then rebuild `DayColumns`: no faster than the archive, slower than the store | ≈ 118 MiB × 2,000+ days ≈ 230 GB a column set; a strategy that reads other columns needs another copy | No: `ssp-postgres` is capped at 1 GiB and also serves sessions, jobs and results | **No** |
| Postgres, one row per instrument per second | same data, row form | Much slower: per-row overhead (~24 bytes of header a row) and millions of rows a day | Several times the column form | No | **No** |
| Replay store (exists, B2) | columnar blocks, zstd level 1, per source-day | 0.285 s open measured, seek 1.3 ms | ≈ 0.35 GB a date for every source (≈ 25 GB for 72 dates) | Yes, on the backup HDD | **Use it**: check that runs read from it and how many days it holds |
| In-process cache, bounded by bytes | decoded days | instant on a hit | each day 90 to 131 MiB | No: the 384 MiB job holds 2 days; a sweep's sequential walk gets no hits (section 8.1) | **No** for days; yes for small things (section 8) |
| Candle files as they are | 1-minute binary files | ≈ 17 ms a file | already on disk | Yes | Fine; fix the repeats instead |

### 9.3 Where Postgres does help

- **What it holds already:** `source_days` (what the scan found), the market table and minute rows (per-day and per-minute summaries such as ATM IV and straddles, read once per job), the admin tables. These are small and fit Postgres well.
- **A finished-trial memo (optional, later):** one row per finished trial, keyed by a hash of everything that decides its result: the resolved strategy document, the date range, each day's data fingerprint (path, size and mtime, or the scan's record), the admin rows in force (rates, sessions, lots, charges, brokerage), the fill model and delay, and the engine's code fingerprint. The value is the run folder that already holds its results. A sweep or a repeated run that asks for an identical trial would reuse that folder instead of walking the days again.
  - Size: a few hundred bytes a trial.
  - Risk: if one input is missing from the key, an old result is shown for a changed input, silently. It needs its own test that changes each input and checks the memo misses. Build it only after the section 1 fixes, and only if the same trials really are rerun often.

### 9.4 Recommended design

1. **Inside a job:** no cache. Open each day once, share it read-only (`Arc`) with everything that reads it, drop it when the walk moves on (sections 1 to 8).
2. **Across jobs, per-second data:** the replay store, as the precomputed on-disk form. First check how many days it holds on `beonedge` and whether builder jobs take it (`StoredSources`) when it does.
3. **Across jobs, candles:** keep the files; their decode is small once the repeats are gone.
4. **Postgres:** small summaries only, plus the optional trial memo of 9.3.

## 10. Caching IV and Greeks

Asked by the operator, 2026-12-21: IV and deltas are worked out again every OHLC minute from the strategy's settings; can they be cached?

**Short answer.** It is not worth a stored cache. One IV solve takes about 0.35 µs (measured, see 10.2), so a typical candle strategy spends about 1 ms a day on IV and Greeks, against about 17 ms to read the day. Storing them would cost gigabytes, and they depend on the admin's rate and session rows, which change. The one gap worth closing: candle sweep trials don't share their pricing the way per-second trials already do.

### 10.1 Where they are worked out and what they depend on

- **The model:** Black-76 on the forward. `greeks::frame_pricing_by` (`greeks.rs:124`) takes, once per frame, the risk-free rate in force for the date (`rate_in_force` over the admin's rate rows), the expiry instant from the session rows, the years to expiry, and the forward from the chain itself (`forward_by`, with the price basis: close for candles). `FramePricing::greeks` (`:148`) then solves IV per strike and side with `blackscholes` 0.24's "Let's be rational" (`implied_volatility`, `:249`) and works out delta, gamma, theta, vega and rho (`black76`, `:273`).
- **Candle forms:** the strategy picks the form (`candles/iv.rs:12`, `candles/delta.rs:14`).
  - `fyers` reads the IV or delta FYERS stored in the candle file: nothing is worked out.
  - `black76` works it out at each bar's close, only when something asks.
  - `black76_frames` works it out at every frame (a minute bar).
- **Who asks:** an ATM IV series (2 solves a minute, `candles/iv.rs` `atm_iv`), delta levels on held legs (one per leg a minute), and strike selection by delta (`spec/strike.rs:326` `deltas`), which solves **every** strike of one side when it picks a strike.
- **What already shares them:**
  - Per-second sweeps: `WavePricing` (`view/wave_pricing.rs`) prices each frame once per wave and keeps each (side, strike)'s Greeks for every trial of that wave, for one day, then drops them.
  - Candle deltas: `CloseDeltas` keeps one frame's pricing in a `OnceCell` (`candles/delta.rs`).
  - Earlier days' ATM IV per minute is already stored in the minutes file the market scan writes (`market_table/minutes.rs`, `atm_iv`).

So the inputs are the candle data (fixed per file), the admin's rate row in force, the session rows (expiry close time, holidays), the price basis and the form. Nothing else in the strategy changes the value. A cache keyed by those would be valid across strategies and runs, but it would have to be thrown away whenever the admin enters or verifies a rate (`rate_import` adds rows after each close) or changes a session or holiday row.

### 10.2 Measured cost

I timed `blackscholes` 0.24's `implied_volatility_from_a_transformed_rational_guess`, the solver the engine calls, in a release build on this cloud box: 2,000,000 solves over 100 NIFTY strikes, both sides, 1 to 7 days to expiry, came to **0.35 µs a solve** (two runs: 0.347 and 0.345 µs). Black-76's Greeks after it are a handful of `exp`, `ln` and normal-CDF calls, ≈ 0.1 µs more (estimate). `beonedge` was not measured; expect the same order.

| Case | Solves a day | Time a day |
| --- | --- | --- |
| Candle strategy: ATM IV + 2 delta-level legs, 375 minutes | ≈ 1,500 | ≈ 0.7 ms |
| Candle strike selection by delta, every minute of a one-hour entry window, 100 strikes | ≈ 6,000 | ≈ 3 ms |
| Candle `black76_frames` over the whole chain (100 strikes × 2 sides × 375 frames) | 75,000 | ≈ 35 ms |
| Per-second, whole chain every second (22,500 frames) | 4.5 million | ≈ 2 s (why the per-second path solves only what it is asked, and shares per wave) |

Against that, reading a candle day is about 17 ms and a per-second day about 430 ms.

### 10.3 Cache options for IV and Greeks

| Option | Size | Speed | Invalidation | Verdict |
| --- | --- | --- | --- | --- |
| Postgres table, per (day, minute, strike, side) | ≈ 75,000 rows a candle day × ~100 bytes ≈ 7 MB a day, ≈ 14 GB for NIFTY's 2,013 CHAIN days, before indexes | One round trip (≈ 0.1 to 0.5 ms) costs as much as hundreds of solves; a bulk fetch of a day's rows is slower than solving the few a strategy asks for | Every rate or session edit invalidates every later day | **No** |
| Files beside the candles | ≈ 48 bytes × 75,000 ≈ 3.6 MB a day | A read of the stored values ≈ the cost of reading the candle day again | Same as above | **No** |
| In memory, one day, shared by a wave (as `WavePricing`) | ≈ 3.6 MB a candle day at most, only what is asked in practice | Free on a hit | None needed: dropped with the day | **Yes**, for candle sweeps once they run in waves (fix 2) |
| In memory, per frame inside one trial | bytes | Saves one `frame_pricing_by` per extra solve: `close_iv` (`candles/iv.rs`) works out the frame's pricing on every call, so `atm_iv` does it twice a minute | none | Small win, safe |

### 10.4 Recommendation

- Keep IV and Greeks worked out on demand; don't store them in Postgres or files.
- When candle trials run in waves (fix 2), give them the same per-day, per-wave sharing that `WavePricing` gives per-second waves. That is where repeated IV work multiplies (trials × days).
- In `close_iv` and `atm_iv`, work out the frame's pricing once per frame (as `CloseDeltas` already does).
- If a strategy really needs the whole chain's Greeks every minute (`black76_frames`), the measured 35 ms a day is still cheaper than storing and reading them back.
- Tests: `tests/unit/core/candles/iv.rs`, `candles/delta.rs`, `close_greeks.rs`, `greeks.rs`, `view/wave_pricing.rs`, `spec/strike.rs`; integration `runs_ohlc*.rs`.

## 11. The borrow-based fix: read once per pass, lend it, drop it

Asked by the operator, 2026-12-21: use Rust's borrowing so that each piece of data is read once in a pass, every consumer takes a reference to it instead of reading the file again, and it is dropped when the pass is done.

**Short answer.** Yes, it works, and it is the right shape for most of the fixes inside one process. Two conditions:
- **The pass must be one day, not the whole run.** Holding every day until the run ends is the memory blow-up of section 8: about 118 MiB a NIFTY day, so a 250-day run would need about 29 GiB.
- **The consumers must run while the day is still alive.** Several repeats happen today because a second consumer runs after the first has dropped the day (the candle survey reads every day before the walk starts; the fill candles are read after the walk ends). Those consumers have to be moved into the day loop before they can borrow.

Peak memory with this pattern: one day open plus the prefetched next one, at most 2 × 160 MiB, the same as today.

### 11.1 What the engine already does

- The clock hands out each day as `Arc<D>` (`clock.rs:69`, `Opened<D> = Result<Arc<D>, ClockError>`), because it opens the next day on a background thread (`clock/opening.rs:25`, `thread::spawn`). A value made on another thread and handed back needs `Arc` or a move. A plain `&` cannot cross `thread::spawn`, which requires `'static` data.
- Trials run on scoped threads (`backtest/threads.rs:16`, `std::thread::scope`). Scoped threads **can** borrow: a `&SourceDays` taken inside the scope is fine, because the scope guarantees the threads end before the day is dropped.
- So the per-second path already does "read once, lend, drop" **within one wave**: every trial of the wave reads the same `Arc<SourceDays>`, and the day is dropped when the last trial is done with it. The repeat is **across** waves (fix 1).

`Arc` costs one atomic count when it is cloned or dropped, not a copy of the data. It is not a second read.

### 11.2 Each top repeat, checked against the code

| # | Repeat | Can a borrow fix it? | What has to change | Peak memory |
| --- | --- | --- | --- | --- |
| 1 | Sweep waves re-read every day | Yes, once days are the outer loop: open a day, step every trial on it with `&SourceDays` inside one `thread::scope`, drop it. The day itself stays an `Arc` from the clock | Reorder `trials::run_trials`/`simulate_wave` so the day loop is outside the wave loop. Finished rows must be written out per day (section 8.4), or trial state grows with trials × days | 2 days + trials' live state, under 64 MiB with rows written out |
| 2 | Candle trials re-read per trial | Yes, the same way. Today each scoped thread in `candle_trials.rs:153-157` calls the whole `simulated()`, which opens its own days | One walk over the days, trials borrowing each `SourceDays`, as in fix 1 | Same; a candle day is a few MiB |
| 3 | Candle day decoded 3 times | Partly. The fill-candle read can become a borrow of the walk's day, by taking each fill's candle while that day is open. The survey cannot borrow the walk's days, because it runs over **all** days first (`candle.rs:160`) | Fold the survey's per-day work (expiries, bars, profile rows) into the walk, then everything borrows one day. Keeping the survey's days for the walk would hold the whole range (≈ 5 GiB over 500 days) | One candle day |
| 4 | Matrix day decoded twice | No. Both passes stream through zstd inside one function (`plan_matrix_day`, then `build`) and keep nothing from the first pass to lend | Project the requested symbol during the first pass (fix 4). This is a single-pass change, not a borrow | Same as today |
| 5 | `check run` decodes every day for the catalogue, then for the run | No. The catalogue scan runs over the whole range before the run starts, so lending its days would mean holding the range | Keep the scan's small records instead (fix 5) | Lower than today |
| 6 | NIFTY decoded twice for some NIFTY strategies (VIX) | Yes, a plain borrow. `VixDay::Sources` already reads VIX from `day.chain()` of the run's own day (`vix.rs:115-123`) | Pass the right flag so the run's open day is used (fix 6); no new lifetimes | Lower: one NIFTY day instead of two |
| 7 | Warm-up reopens earlier days | No, the earlier day is already dropped when the gap appears. A borrow cannot outlive its owner | Keep a small owned copy of the tracked bars (a ring of K days, KB each) | Same |
| 9 | Market scan opens NIFTY per underlying | Yes, once the scan loops by date: open NIFTY's day, lend it to each underlying's rows, drop it | Group `write_market_days` by date | One NIFTY day |
| 10 | Feed re-reads per instrument and per page | Per instrument: yes, inside one request (one walk, every instrument borrows the day). Per page: no, each page is a separate HTTP request handled by `async` code, which needs `'static` data; borrows cannot span requests | Keep the cursor in the stream's own state (owned), and cap open streams | One day per open request |
| 13 | Run page re-reads the run's files per route | Within one request: yes (one `OnceCell` per file, handlers borrow from it). Across routes: no, each is its own request | A shared cache needs `Arc` and a size cap (section 8.4) | Same within a request |
| Python worker, analyses, feed vs app | Separate processes | No: a borrow lives inside one process. Across processes the options are files (already), shared memory, or mmap of an uncompressed form | Leave as is; each process reads its inputs once already | n/a |

### 11.3 How to write it so it stays simple

- **Keep `Arc` at the day's root, borrow below it.** The clock already returns `Arc<SourceDays>`. Inside the day loop, pass `&SourceDays` (or `&DayColumns`, `&ChainDay`) to every consumer. Do not put a lifetime parameter on long-lived structs such as `Runner` to hold a day across days; that would either fail to compile or keep days alive too long.
- **Owned copies only for small things that must outlive the day:** warm-up bars, fill marks, a VIX series for the market scan. Each is KB, not MiB.
- **Scoped threads for parallel consumers** (as `threads.rs` does), so trials can borrow the day without `Arc` clones per trial.
- **Never across an `.await` or a request:** HTTP handlers and the feed's streams own their data or hold an `Arc`.
- **Tests that prove one read:** a `cfg(test)` open counter in the archive and candle openers, asserting one open per file per run (sections 6 and 7 of this audit).

### 11.4 Order of work with borrowing

1. Fix 6 (VIX from the open day): a borrow that exists already; smallest change, lowers memory.
2. Fix 3, fill candles taken during the walk: a borrow of the walk's day.
3. Fix 2 and then fix 1: days outside the trials, trials borrowing each day on scoped threads, rows written out per day.
4. Fix 3, survey folded into the walk.
5. Fixes 9 and 10 (per instrument) where the same pattern fits.

Fixes 4, 5 and 7 are not borrow problems: they need a single-pass read, stored scan records and a small owned ring.

## 12. Re-checked against engine 1.5.0 (`main` at `890d139`, 2026-12-21)

The operator pushed engine 1.5.0 the same afternoon: `890d139` on `main`, tag `v1.5.0` on `ba701a8`, workspace version 1.5.0. It has 8 commits over `c19568b`: E25 T1 (SPEC-43, daily bars of an index's spot on candles, with `ln` and `stdev`), the test stack's builder budget set to its measured 1,024 MiB (DEP-20), and release and CI script fixes. The branch was rebased onto it with no conflicts.

**What changed for this audit:**
- **Every finding still stands.** The files it cites moved by a line or two in `runner.rs`, `walk.rs` and `candle.rs`; the references above are updated. `trials.rs`, `candle_trials.rs`, `days.rs`'s VIX flag, the matrix plan, the store and the results routes are unchanged.
- **New read, inside a run: fine.** `candles::daily::DailySpots::read` reads each session's `1MIN/INDEX` spot file once per run, from the longest daily lookback before the first day to the session before the last, and keeps one bar per session (a few dozen bytes each). Nothing in the run reads those files twice.
- **New read, across a candle sweep: a repeat.** `daily_spots` is called inside `simulated()` (`candle_run.rs:309`), so every candle trial, and every embargo pass, reads all those INDEX files again. It joins fix 2: read `DailySpots` once per sweep and lend it to every trial by reference (section 11). Holding it costs almost nothing (one bar per session).
- **Small extra:** `DailySpots::read` checks with `is_file` every calendar day between the first session and the last to label days the candles hold but the calendar does not count. Those are stats, not reads.
- **Memory:** section 8.1 now carries the test stack's measured sweep peaks (540 and 688 MiB) and its 1,024 MiB builder budget.
- **Caching sections (9, 10):** unchanged. `ln` and `stdev` are cheap per sample; daily bars are built once per run from the INDEX files.

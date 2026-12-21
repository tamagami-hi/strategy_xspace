# I/O audit: duplicate reads and redundant writes (2026-12-21)

Status: audit only, read from `main` at `c19568b`. No code was changed, built or timed. Fixes below are proposals for the operator and the local agents to review before any build.

**The answer.** Yes, the same files are read more than once. The biggest waste is in **sweeps**: each wave of per-second trials, and each single trial on candles, decodes every day of the range again. In a **single run**, a candle chain day is decoded three times, a matrix day twice, and in `ssp-app check run` one NIFTY chain file is opened five times (two full decodes and three header reads), which is most likely what showed up in testing. Every fix below keeps the results the same; the first five remove most of the repeated decode time.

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
| 1 | Every day of the range, per sweep wave (per-second) | `backtest/trials.rs:116` calls `simulate_wave` once per wave | waves = ⌈T / wave size⌉; wave size from `WAVE_BUDGET_BYTES` 64 MiB (`trials.rs:15-49`); e.g. 4 legs over a year gives 19 trials a wave | 200 trials, 250 days: about 10 extra waves × 250 × 0.43 s ≈ 18 min | Short term: measure the real per-trial state and raise the wave budget or tighten `STATE_ROW_BYTES`. Long term: loop days outside, open each day once and step every trial on it | Medium to high |
| 2 | Every day of the range, per candle trial | `backtest/candle_trials.rs:126`, again per embargo pass at `:131` | T trials × (survey + Clock + fill reads) × D days | 100 trials over 500 days ≈ 25 to 40 min, against seconds if shared | Run candle trials in waves like the per-second path (`walk_wave` with document slices), grouping trials by `PathSource` settings; read Dhan ticks once per sweep (`Arc`); re-simulate only trials an embargo changes | Medium to high |
| 3 | Each candle run day's chain file, three times | survey `backtest/candle.rs:163`, Clock `candles/path_source.rs:302`, fill candles `backtest/candle_fills.rs:46`; stocks the same for EQUITY, futures and chain (`candle_stock.rs:191,194`, `stock_source.rs`, `candle_fills_stock.rs:39,42`) | 3 × D per run (plus `built_bars` each time for bars other than 1m) | 2 × D extra decodes, about 15 s over 500 days; more for stocks, since EQUITY holds every stock | (a) take each fill's candle while the day is open in the walk; (b) with no indicator profile, drop the survey and take expiries and bars from the Clock's day, refused opens becoming left-out days through `LeftOut::of_failed_open`; (c) with a profile, hand the survey's decoded day to the Clock through a one-day `Arc<ChainDay>` | Medium |
| 4 | Every matrix day, decoded twice | `archive/matrix/plan.rs:79` `scan_matrix_day`, then `build` (`:36-58`); also on the store fallback (`store/day_source.rs:126,153`), warm-ups and windows | per day × matrix source | STOCKS +2.5 s a day (5 s instead of 2.5 s); INDICES_FnO about +0.06 to 0.1 s | Do what the chain's `once.rs` does: a run asks for one symbol (`backtest/matrix.rs:211`), so project its cells during the scan and build in one pass; keep plan + build only when the projection would go over budget | Low to medium |
| 5 | `check run` decodes every run day twice | `ssp-app/src/check_run_source.rs:129` `scan_where` (full decode, also every INDICES_FnO day of the range for an index strategy), then the run's own open | N days per `check run` | About the whole run's decode time again (A7: 18.6 s for 41 days), plus a header read of every day of every underlying (`check_run_source.rs:94`) | Keep scan records keyed by segment path + size + mtime (the store's `verify_stat` check) so the CLI reuses them as the server reuses `source_days`; scan the matrix only when `matrix::source_kind(document)` is `Some`; limit `index_days` to the traded underlying and range | Low (CLI only) |
| 6 | NIFTY's chain decoded twice a day for NIFTY strategies with no option legs that still read the chain (spot breakout, expressions, futures legs) | `backtest/days.rs:121` passes `own_chain = trades_options(document)`, so `VixSource` opens NIFTY again (`vix.rs:51-67`); same rule in `named_sources` (`expressions.rs:297`) | per day | +0.3 to 0.43 s a day | Pass "the run's sources hold this chain" (`index && reads_chain(document)`); `VixDay::Sources` already reads VIX from `day.chain()` | Low |
| 7 | Earlier run days reopened for warm-up after a gap | `runner.rs:84,123` reset `warmed`; `walk.rs:243-244` reruns `warm::walk` over dates just walked; on the first day the warm-up and `warm_windows` (`window.rs:86`) open the same days | K × (1 + left-out days + source switches) | K × 0.43 s per gap | Keep the tracked bars of the last K days in a small ring and seed from it; share one `Arc<SourceDays>` between the window read and the first warm-up | Medium |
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

- The A7 second pass that reopened each run day to find the largest (17.96 s of 36.6 s) is gone: `walk.rs:232` tracks it during the walk.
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

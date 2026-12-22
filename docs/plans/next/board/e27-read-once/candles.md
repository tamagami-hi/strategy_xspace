# E27, part 2: the candle path, the hybrid path and the candle replay

Read [the README](README.md) first: its ownership model, its proof rules and its order of work bind every task here. Line numbers are at `1239c9b`.

## The candle path today

**One index run** (`simulate_on_candles`, `backtest/candle_run.rs:274-322`):
1. `candle_days` (`:286`, `backtest/candle.rs:101-150`) walks the run timeframe's tree (its CHAIN, INDEX, India VIX and FUTURES folders, `index_days_at`, `candles/calendar.rs:42-66`), and the 1MIN tree too when the run's timeframe is not 1m (`chain_days_at`, `:68-85`), then all nine timeframes' trees again (`Timeframe::every`): the 1MIN tree twice, the run's own timeframe twice when it is not 1m, every other timeframe once.
2. `survey` (`:295`, `candle.rs:152-180`) reads **every run day** with `source.read(date)`, a full zstd decode, plus `built_bars` for bars other than 1m. It keeps the expiry, `DayBars` and, with a minute profile, the day's minute rows; each `ChainDay` drops at the end of its loop turn. A refused file becomes a left-out day (`surveyed`, `candle.rs:182-196`). With a profile, `earlier_rows` (`:226-260`) also reads days before the first run date.
3. `sale_ticks` (`:296`) and `daily_spots` (`:309`) take `days.run_dates()`, which leaves out the survey's left-out days (`session.rs:24-29`).
4. The clock opens each day on its thread: `PathSource::open` (`candles/path_source.rs:301-314`) decodes the file **again**, walks it into columns and drops the `ChainDay`.
5. `finished` writes the run, then `fill_candles` (`candle_fills.rs:32-57`) decodes **every day with a fill a third time**, after every `SourceDays` is gone.

**One stock run** (`candle_stock.rs:57-91`): `stock_survey` reads EQUITY and the futures file (`bar_day`, `:192`; EQUITY is decompressed whole, `Rows::Symbols` filters only at decode), then the chain (`:195`). The clock's `StockSource::walked` (`candles/stock_source.rs:272-311`) reads all three again, EQUITY once more in `traded_on` (`:313-325`) when the run reads volume without an equity leg. `stock_fill_candles` (`candle_fills_stock.rs:22-53`) reads them again for every day with a fill.

**Candle sweep trials** (`candle_trials.rs:139-181`): `threads` scoped workers each take whole trials and call `one_trial` (`:112-137`), which runs the whole `simulated()` (`:126`): folder walks, survey, `sale_ticks`, `DailySpots::read`, a clock and a walk, all for one trial, and again for each embargo pass (`:128-133`).

Opens per file for T trials over D days with P passes (from the code, never counted):

| File | Today | After T11 to T13 |
| --- | --- | --- |
| CHAIN, each run day | T × P × 2, plus T on fill days | one a wave pass, plus the survey's one a group for a document with a minute profile (T22) |
| CHAIN, earlier profile days | T × P | once a group |
| INDEX spot, each daily-bar session | T × P | once a group |
| Dhan CSV, each run date | T × P | once a group |
| candle folder trees | T × P × (2 walks of 1MIN, 2 of the run's timeframe when it is not 1m, 1 of each other of the 9 timeframes) | once a group |

**Size of a decoded candle day (estimate, from struct layouts).** `Cell` is 96 B; a `ChainFrame` is about 280 + 200·w bytes for w strikes; 375 frames make 3.9 MB at w = 50, 7.6 MB at 100, 11.4 MB at 150. Never measured: M0's R10 bounds one NIFTY, one SENSEX and one stock CHAIN day.

## T6: the candle path's small exact fixes (three commits)

### T6a: `atm_iv` prices its frame once

**Today.** `atm_iv` (`candles/iv.rs:103-113`) calls `side_iv` for the call and the put; under `black76` and `black76_frames` each calls `close_iv`, which runs `frame_pricing_by(.., PriceBasis::Close)` (`iv.rs:92-101`): the rate in force, the expiry instant and the forward, twice a minute. Callers, through `close_value` (`candles/iv.rs:115-126`): `path_minute_rows` (`market_table/minutes.rs:188`, the survey's rows) and `candle_minute` (`spec/candle_iv.rs:33-46`). CPU only.

**Change.** For the Black-76 forms, price the frame once with `frame_pricing_by(.., Close)`, then take `greeks` for the call and the put at the ATM strike. `fyers` is unchanged. Equal: `side_iv` maps errors to `None` with `.ok()`, and `atm_iv`'s `?` returns `None` on either.

**Tests first.** `tests/unit/core/candles/iv.rs`, `atm_iv_prices_its_frame_once`: a `cfg(test)` thread-local counter on `frame_pricing_by` (`greeks.rs:124`), included by T1's `#[path]` pattern; 1 a call. Fails today with 2. Guards: `close_greeks.rs`, `run_iv.rs`, `run_iv_frames.rs`, `minute_rows.rs`.

### T6b: the stock price is looked up only where a floor needs it

**Today.** Every order placed calls `floor_of` (`sim/book.rs:77-82`, from `:195`), which calls `price_of` (`costs/ticks.rs:229-231`) **eagerly**. With no spot in the quote, `price_of` falls back to `StockPrices::last_before`, which reads EQUITY minute files, then FUTURES files (`candles/stock_price.rs:54`, `:64`); for a symbol no EQUITY file holds, `latest` walks back through every earlier EQUITY date (`stock_price.rs:101-104`), so the reads an order has no bound. `SaleTicks` holds `StockPrices` only for a stock document that trades options (`backtest/candle.rs:51-57`); every other document's `price_of` reads nothing. `SaleTicks::floor` (`ticks.rs:251`) uses the price only at `nse_rule` (`:274`): an option with no Dhan or NSE tick.

**Change.** `SaleTicks::floor` takes `underlying_paise: impl FnOnce() -> Option<i64>` and calls it only at `nse_rule`. `floor_of` passes `|| ticks.price_of(context.date, now, quotes.spot(now))`. `book.rs:81` is the only caller. Equal: `price_of` has no other effect. A per-date memo of one symbol's closes is not built: `SaleTicks` and `StockPrices` derive `PartialEq`, which a `Mutex` breaks.

**Tests first.** `tests/unit/core/backtest/ohlc_stock_candles.rs`, `a_futures_order_reads_no_equity_file`: a stock document that trades an option and a future and reads no volume (so only orders open EQUITY), on a stock candle day where the future's order meets no spot: EQUITY `decodes()` is 0. Check first that the fixture gives `spot(now)` `None` there; if not, write the day. Fails today with at least 1. A futures-only document would pass today, since it has no `StockPrices`.

### T6c: the hybrid path's restarts reuse the rows already read

**Today.** `with_earlier` (`backtest/candle.rs:203-224`, from `hybrid_days.rs:140`) calls `earlier_rows` (`:226-260`) at every restart. That decodes the candle days before the restart, newest first, until each series has its days, although the survey or an earlier restart read many of them; `or_insert` then drops the new rows (`:219-221`).

**Change.** `earlier_rows` takes the rows already held (`&BTreeMap<Date, Vec<MinuteRow>>`): for a held date it counts and returns those rows without a read; it reads only dates not held. Equal: the held rows come from the same `rows_of` over the same day and profile, and `or_insert` kept them anyway.

**Tests first.** `tests/unit/core/backtest/hybrid.rs`, `a_restart_reuses_the_rows_the_survey_read`: a candle day before the first run date that both the survey's earlier read and a restart's reach has `decodes()` 1 (2 today); a day walked on candles before the restart is decoded once less than today. Guards: `golden_hybrid.rs`, `hybrid_trials.rs`, `candles/minute_rows.rs`. `hybrid.rs` is at 352 lines and T2 adds a test to it too: whichever lands second splits it (rule 14).

**T6, all three.** **Same bytes:** the README's goldens. **Memory:** the same. **Blast radius:** low (`iv.rs`, `ticks.rs`, `book.rs`, `candle.rs`). **Journeys:** `candleDay.spec.ts`. **Who:** cloud; local re-measures R4.

## T11: fill candles taken while the day is open

**Today.** Step 5 above: `fill_candles` and `stock_fill_candles` decode every day with a fill again, after the walk.

**Why a plain borrow is not enough.** The walked `SourceDays` holds path columns only (`walked_columns` to `walk_minute`, `candles/path_day.rs:151-214`): one price a walk point, in the order's point sequence for each side. A fill candle needs one strike's raw open, high, low and close (`candle_of`, `candle_fills.rs:139-163`, reads `ChainDay` cells), which the columns cannot give back exactly. So the raw cells travel with the day.

**Change.**
- `clock/sources.rs`: `SourceDays` gets `candle_cells: Option<CandleCells>`, with `with_candle_cells` and `candle_cells()`. `heap_bytes` does not count it (decision 2).
- New owned `CandleCells` in `candles/`: `Chain(ChainDay)`, and `Stock { minutes: Option<StockMinutes>, chain: Option<ChainDay>, grid: FrameGrid }` with `grid` the day's `grid_on(date)` (the stock chain's own grid is the day's `walked().grid`: `close_on` and the chain's `close_of` differ, `stock_source.rs:124-132`, `path_source.rs:173-178`).
- `PathSource::open`: after `self.walk(&day)`, **move** `day` into the cells. `StockSource::walked`: keep the minutes the matrix was built from (the bars if built, else the read minutes), move the chain in, and let `traded_on` borrow `Option<&StockMinutes>` (`StockTraded::of` already borrows), so nothing is cloned. Split `stock_source.rs` (376 lines) and `candle_run.rs` (398 lines) in this change.
- `Runner::close` (`runner.rs:176-222`): take `Arc::clone(&run.day)` before `finish_session` consumes `run`. After it, when `day.candle_cells()` is `Some` and the day's row says `DataSource::Candles` (today's `candle_dates` filter, `candle_fills.rs:59-64`): extend the runner's own `FillMarks`, kept for the whole run, from `outcome.events` (`crossings`, `floors`, `togethers` already take `&[Event]`, `:76-124`), before T9's filter drops any event kind, then push the candles of `outcome.fills`, filtered as `by_day` does, to a new `Simulated.candle_fills: Vec<FillCandle>`. The clone drops at the end of `close`, before the next `next_day`, so the prefetch and `days_opened_cold` are unchanged.
- `candle_of` takes the grid and order from `SourceDays::walked()`, which `PathSource::walk` sets to the same `grid_of(day)` and `order` (`path_source.rs:197,216-220`).
- `finished` writes `CandleFills { fills: simulated.candle_fills }`. The reads in `fill_candles` and `stock_fill_candles` go; `candle_of`, `named` and `frame_of` stay.

**Why the bytes stay the same.** Marks are keyed per day: `(leg, key, ts)` carries the date in `ts`, and fill ids are unique, so maps built day by day equal maps built from every event at the end. A mark is written at the decision, never after its fill, so a fill on a later day than its order still finds it in the run's kept marks. Order: days ascending, then `outcome.fills` in order, which is `by_day`'s `BTreeMap` order with fills in vector order. With an embargo, the last pass's runner holds the last pass's candles. In a hybrid run only candle days carry cells.

**Tests first** (new `tests/unit/core/backtest/ohlc_reads.rs`, included from the split-off module):
- `an_ohlc_run_decodes_each_chain_file_at_most_twice`: a put-credit document, Monday to Friday on a copied `RUN` fixture; every CHAIN file's `decodes()` is at most 2 (survey and walk). Fails today with 3 on fill days.
- `a_stock_run_decodes_no_file_after_its_walk`: `ohlc_stock_support` legs; no EQUITY, futures or chain decode after the walk. Fails today.
- Guards: `golden_candles.rs`, `golden_hybrid.rs`, `candle_trials.rs` (`each_candle_trial_writes_byte_for_byte…`, `…three_threads…`, `…purged…`), `ohlc_candles.rs`, `ohlc_stock_candles.rs`; integration `runs_ohlc*.rs`, `runs_hybrid*.rs`, `check_run_ohlc.rs`.

**Memory.** At most two `ChainDay`s live during the walk, the current day's and the prefetched one's, where today one is transient on the prefetch thread: a single run peaks up to one `ChainDay` higher (about 4 to 11 MiB at 50 to 150 strikes, estimate), and the post-walk read is gone. Cells could shrink to five numbers a cell (40 B instead of 96 B) later, only if measurement asks.

**Blast radius:** medium (`sources.rs`, `path_source.rs`, `stock_source.rs`, `runner.rs`, `days.rs`, `candle_fills*.rs`, `candle_run.rs`). It comes after T10 because both change `Runner::close` and `Simulated`. **Journeys:** `candleDay.spec.ts`, `charts.spec.ts`. **Who:** cloud; local re-measures R4 and R8.

## T12: candle trials walked together, in groups

**Change.** Candle trials use `walk_wave` as per-second waves do (`walk.rs:90-293`), instead of one trial a thread. Move `simulate_on_candles`, the `path_source*` helpers and `Walking` out of `candle_run.rs` into a new `backtest/candle_walk.rs`.
- **Groups.** `struct CandleKey { walker: Walker, options: bool }`: `walker` is the trial's `PathSource` or `StockSource`, both `Eq` (`path_source.rs:64-78`, `stock_source.rs:35-48`; derive `PartialEq, Eq` on `Walker`, `candle_stock.rs:24-28`); `options` is `matrix::trades_options(doc)`, which decides `SaleTicks`. Trials with equal keys walk together, in trial order; groups run one after another. No parameter found at `1239c9b` changes a walker: a strike rule's `type` is a literal (`spec/read.rs:183-189`), and the choice parameters (`spec/read_strike.rs:61,107,161`, `spec/read_legs.rs:56,126,137`) pick a selection, a direction, a mode, a side, an action or a future's slot, none of which the walker reads. So a sweep is one group today; the key is kept so that a trial never walks another trial's source.
- **Shared once a group, in an owned `CandleWalk`:** `source: Walker`; `days: RunDays`, cloned into each wave's `Feed` (`RunDays` derives only `Debug`, `backtest/session.rs:15`; T7 adds `Clone`); `survey: Survey`, whose profile reads are the **union** of the group's `minute_reads` (result-safe: `earlier_days` takes the newest complete days before today, `market_table/minutes.rs:215-233`, so extra older rows are never read, and a document with no minute reads never reads the rows); `ticks: Option<SaleTicks>`, lent through `Wave.ticks` (already `Option<&SaleTicks>`, `days.rs:58`); `daily: Option<DailySpots>`, read at the group's **largest** lookback, and a trial whose own lookback is 0 gets no view, as today it gets no `DailySpots` (`backtest/daily.rs:38-41`); `model: Model`.
- **`DailyView`** in `candles/daily.rs`: `pub fn view(&self, lookback: usize) -> DailyView<'_>`, `DailyView { spots: &DailySpots, lookback }` with `before(date)` (today's body, `:86-102`, taking the view's lookback), `lookback()` and `label()`. `label()` filters `unlisted` to days on or after the trial's own first session, the `lookback`-th session before the first run date, so `DailySpots` also keeps `dates.first()`. Exact: the shared map is a superset of each trial's own, `before(d)` takes the newest `lookback` sessions before d, which lie in both maps, and only the label's range depends on the earliest key (`unlisted`, `:52-66`). `Runner.daily` (`runner.rs:59`) becomes `Option<DailyView<'a>>`, and `seed_day` (`backtest/daily.rs`) takes it. `Feed.daily` moves to a new `Wave.daily: Option<&'a DailySpots>` (per-second waves set `None`), and `walk.rs:180` builds each runner's `spots.view(lookback(document))` (`backtest/daily.rs:18-26`).
- **Waves in a group:** `candle_wave_size = max(threads, WAVE_BUDGET_BYTES / candle_state_bytes)`, clamped to the group's trials, with `candle_state_bytes = state_bytes(..) + days × CANDLE_DAY_STATE_BYTES`. `CANDLE_DAY_STATE_BYTES` is measured by the local session (R5's candle half): candle trials keep equity, events and path (`keep_equity: true`, `candle_run.rs:304`), so candle waves pass T9's `Keep { equity: true, run_files: true }`: each candle trial writes a whole run (`write_run`, `candle_run.rs:156`). Equity alone can reach 375 points × about 48 B ≈ 18 KiB a traded day (estimate). The `threads` floor keeps today's parallelism: today `threads` trials already hold their whole state at once.
- **Embargo.** `purge::settled` (`purge.rs:118-147`) takes the rewalk as a closure, so `again` (`:90-117`) stops calling `simulate_wave` directly and per-second and candle waves share one loop. Each pass rewalks only the trials `spanning` shortened, as one wave with their `entries_end`: the same sequence of passes a trial as today's `while`.
- **Finishing.** `finished` borrows `(&Walker, &Survey)` from the `CandleWalk` and takes the trial's documents, `Simulated` and `DailyView` label. Trials finish in parallel with `threads::each` over owned per-trial bundles, each writing its own folder; `done(index, summary)` is then called in index order. `checked_documents` (`candle_trials.rs:93-110`) still refuses before any trial is written. A single run is a group of one through the same code.

**Ownership.** `CandleWalk` is owned by the sweep call and outlives each wave without tying `Runner` to it; waves borrow it (`Wave<'a>`, `Runner<'a>` already borrow). The day stays the clock's `Arc`.

**Tests first** (new `tests/unit/core/backtest/candle_trial_reads.rs`; the test file `candle_trials.rs` is at 262 lines):
- `a_candle_sweep_decodes_each_chain_file_once_a_wave`: 3 trials on 1 and on 3 threads; CHAIN `decodes()` equals the waves (1) plus the survey (1). Fails today with 6 to 9.
- `an_embargo_pass_rewalks_each_day_once_for_the_trials_it_shortens`: 2 BTST trials, embargo 1. Fails today.
- `a_daily_bar_sweep_reads_each_spot_session_once`: the `range` document; INDEX `decodes()` 1. Fails today with 2.
- `trials_on_different_sources_walk_apart_and_write_their_own_runs`: no parameter makes two walkers, so the test hands the grouping two documents of its own whose walkers differ (one reads volume, one does not); two groups, bytes equal each own run, CHAIN decoded once a group. It fails to compile first; prove it by keying groups by `options` alone once.
- `trials_of_two_lookbacks_share_one_read_and_label_as_their_own_runs`: bytes equal each own run, INDEX once. The count fails today.
- `tests/unit/core/candles/daily.rs`, `a_view_at_a_shorter_lookback_equals_a_read_at_it`: `view(2)` of `read(5)` gives `before` and `label` equal to `read(2)`'s. It fails to compile first; prove it by breaking the label filter once.
- No unit test runs candles with a Dhan folder; a Dhan-once test needs a fixture first (say so in the report if not added).

**Same bytes:** `candle_trials.rs`'s three byte-for-byte tests (`each_candle_trial_writes_byte_for_byte_the_ohlc_run_of_its_own_values`, `a_trial_reads_the_earlier_sessions_as_its_own_run_does`, `candle_trials_on_three_threads_write_what_one_thread_writes`) and its purge test `a_hold_past_the_window_on_candles_is_purged_and_counted_as_per_second`, `hybrid_trials.rs`, `hybrid_stock_trials.rs`, `golden_candles.rs`; integration `runs_ohlc_sweeps.rs`, `runs_hybrid_sweeps.rs`; locally R7's trial folders.

**Memory.** Lower per trial in flight: today `threads` × (two open days, transient `ChainDay`s, an own `Survey`, `DailySpots`, `SaleTicks` and state); grouped, two open days and two `ChainDay`s, one `Survey`, `DailySpots` and `SaleTicks`, and wave × state. At wave = `threads` it is below today (the allocator bake-off of 2026-12-19 measured a 6-thread candle sweep's peak anonymous memory at 690 MiB under mimalloc, [containers-and-deployment](../../../../manual/containers-and-deployment.md)); larger waves trade memory for fewer reads under the measured budget.

**Blast radius:** medium to high (`candle_trials.rs`, new `candle_walk.rs`, `walk.rs`, `runner.rs`, `purge.rs`, `candles/daily.rs`, `backtest/daily.rs`, `candle_run.rs`, `hybrid.rs`). **Journeys:** `sweepSetup.spec.ts`, `candleDay.spec.ts`. **Who:** cloud; local measures `CANDLE_DAY_STATE_BYTES` first and re-measures R7.

## T13: the candle survey folded into the walk (runs without a minute profile)

**Today.** Step 2 above decodes every run day before the walk, only to keep each day's expiry and `DayBars` (and refusals).

**What a naive fold misses.**
1. `run_dates()` drops the survey's left-out days, and `sale_ticks` and `daily_spots` read it after the survey. Folded, refused days stay in the clock's list; the open fails and the walk's `Err` arm leaves the day out with `LeftOut::of_failed_open` (`walk.rs:253-257`), the same function and the same `ClockError::Candles(Refused { .. })` the survey builds (`candle.rs:190`). `SaleTicks::read` then reads Dhan files for refused days too. A day's ticks are read only by its own orders, so results are unchanged, with one exception: an unreadable Dhan file of a refused day, never opened today, would refuse the run (`read_day`, `costs/ticks.rs:163-177`). The builder writes a test for that case and either reads each date's Dhan file in the opener after its chain read succeeds or adds a question row (rule 18) before landing. `DailySpots` may read one more session at the edges: `before()` is unchanged, but the label takes the **walked** first and last dates (`DailyView::label(first, last)`).
2. A day can read well and still be left out by the open: a refused India VIX file (`path_source.rs:304-309`), or the stock `traded_on` and VIX reads (`stock_source.rs:301-310`). Today the survey has already kept that day's expiry (`run.json`'s `chain_expiries`) and `DayBars`. So facts are recorded when the chain read succeeds, not when the open succeeds.
3. `earlier_rows`' `first` is the first date not refused (`candle.rs:175`); an off-grid day still counts (`:194`).

**Change.**
- Split each open into a read and a finish: `PathSource::open` = `read(date)` (exists, `:227`) + `opened(day) -> Result<SourceDays, ClockError>`; `StockSource::walked` = `read_day(date)` + `opened(date, read)`.
- New `backtest/candle_survey.rs`: `Surveying { walker: Walker, book: Arc<SurveyBook> }` implements `Opens<Day = SourceDays>`. It calls `read`; on `Ok` it records `DayFacts { expiry, bars }` in `SurveyBook.facts: Mutex<BTreeMap<Date, DayFacts>>` (`DayBars::of`, `candle_bars.rs:22-30`, takes the `ChainDay`; the stock form is `candle_stock.rs:201-210`), then calls `opened`. On a refusal or any other error it records nothing, as the survey does. `Arc<SurveyBook>` because the opener runs on the prefetch thread. After the walk, `Survey { expiries, bars }` is taken from the book; `finished` is unchanged.
- A document **with** a minute profile keeps today's survey: that is T22.
- The hybrid path keeps its survey pre-pass: its refusals decide `on_candles` and the minutes-first fallbacks before the day opens (`hybrid_days.rs:46-51,164-218`), and restart events fire before the open (`walk.rs:215-217`).

**Tests first** (in `ohlc_reads.rs`):
- `an_ohlc_run_without_a_profile_decodes_each_chain_file_once`: CHAIN `decodes()` 1. Fails today with 2.
- `a_bar_run_decodes_each_minute_chain_file_once`: a 5m run, each 1MIN CHAIN file 1. Fails today.
- `a_stock_run_decodes_each_equity_futures_and_chain_file_once`. Fails today.
- `a_refused_chain_day_is_left_out_as_before`: a copied `RUN` week with one day's CHAIN file replaced by a case from `tests/fixtures/candles/broken/`; that day's `left_out` entry has the refused status and the detail its refusal names, and `run.json`'s `chain_expiries` leaves it out. No golden holds such a run, so the test states the entry from the case's refusal, not from the code's output. Guard; prove it by breaking the `Err` arm once.
- `a_day_left_out_for_its_vix_file_keeps_its_expiry_and_bars`: `chain_expiries` and the bar events include it. Passes today; it fails on a fold that records facts at the open's success.

**Memory:** lower: the survey's transient `ChainDay` goes; the facts equal today's. **Blast radius:** medium (`path_source.rs`, `stock_source.rs`, new `candle_survey.rs`, `candle_walk.rs`). **Journeys:** `candleDay.spec.ts`, `sweepSetup.spec.ts`. **Who:** cloud; local re-measures R4, R7 and R8.

## T14: Close-basis pricing shared per frame and per wave

**Today.** `WavePricing` memoizes Mid-basis pricing only (`frame_pricing` → `PriceBasis::Mid`, `greeks.rs:116-122`; `view/wave_pricing.rs:69,81,100`). Candle IV and delta use `PriceBasis::Close` and never consult it (`spec/candle_iv.rs:30,39`, `spec/candle_delta.rs:42,83`). Per trial, the per-second path has a frame memo (`spec/run_market.rs:96-106`) and candles have none: each `iv()` of a leg prices its frame again (`candle_iv.rs:20-31`). A delta strike rule solves every strike of a side (`spec/strike.rs:326-333`).

**Change.**
1. **Per trial:** `Strategy.close_pricing: Cell<Option<(u64, Priced)>>`, keyed by the snapshot's stamp, copied from `frame_pricing` (`run_market.rs:96-106`). Read by `candle_option_iv`, `candle_minute`, `candle_delta` and `candle_deltas` (`candle_delta.rs:29-58`, through a new cell in `CandleRead`, `:14-20`).
2. **Per wave:** `DayPricing`'s `FrameMemo` (`wave_pricing.rs:23-27`) becomes `mid: OnceLock<Priced>`, `close: OnceLock<Priced>`, `greeks: Mutex<Vec<(PriceBasis, Side, usize, Greeked)>>`. Candle readers consult `view.shared_pricing` (`view.rs:118-120`) first. `CloseDeltas` (`candles/delta.rs:73-111`) keeps its own `OnceCell`, now filled from the shared memo, so `risk_free_rate()` still reports only pricing this trial used. `walk.rs:140` already makes a `WavePricing` for any wave of two or more, so T12's waves get it with no other change.

**Ownership.** The memo lives in the wave's `DayPricing`, behind the day's `Arc`, and drops with the day (`PricedDay`, `wave_pricing.rs:34-38`); it grows only with what is asked.

**Tests first.**
- `tests/unit/core/view/wave_pricing.rs`, `two_candle_trials_in_a_wave_price_each_close_once`: threads 1, a delta strike rule; Close pricings equal the frames (T6a's counter). Fails today with 2 × frames.
- Guards: `tests/unit/core/backtest/trials.rs`'s `a_wave_that_reads_atm_iv_runs_each_trial_exactly_as_its_own_run`, `candles/delta.rs`, `close_greeks.rs`, `run_iv*.rs`; integration `runs_ohlc*.rs`; `ohlc_own_delta.rs`.

**Memory:** a few MB a candle day at most (audit 10.3, estimate), dropped with the day. **Blast radius:** low to medium (`wave_pricing.rs`, `candle_iv.rs`, `candle_delta.rs`, `candles/delta.rs`, `spec/strategy.rs`). `spec/strategy.rs` is at 373 lines and `spec/run_market.rs` at 377: keep the memo's code in `candle_iv.rs` (86) or `candle_delta.rs` (90). **Journeys:** `sweepSetup.spec.ts`. **Who:** cloud; local re-measures R4 and R7.

## T20: the candle replay reads its day once

**Today.** `open_candles` (`http/replays/candle_open.rs:144-182`) reads the CHAIN file in `CandleReplayDay::open_index` (`candles/replay_day.rs:56-78` → `replay_day/build.rs:24-82`), copies every cell and drops the `ChainDay`. After database work, `minute_attached` (`replay/attach_candles.rs:126-166`, in `ssp-app`) runs `minute_day` in a second `spawn_blocking`: a survey that reads the file a second time, then `source.open(date)`, a third (`backtest/candle_replay.rs:59-104`). The survey also works out the replay date's own minute rows, which nothing reads (`earlier_days` reads dates before today only).

**Change.** Read the 1MIN `ChainDay` once in the open; build `CandleReplayDay` from `&ChainDay` (split `build::chain_day` into read and build); return the `ChainDay` **owned** beside the watched day, because `open_candles` awaits database work between the two `spawn_blocking` calls (`candle_open.rs:170-177`) and a borrow cannot cross `.await`. Move it into `minute_attached`'s closure and call `minute_day(ask, Some(day))`, which takes the facts from it and calls `PathSource::opened(day)` (T13's split), with `built_bars` first for bar timeframes. It first runs `read_at`'s checks on the shared day (`spot_named` and `off_grid`, `candles/path_source.rs:257-261`; the replay's own read runs neither), so a refusal reads as today. Share only when the places are equal (same underlying, 1MIN). Skip the replay date's own minute rows. For a one-day ask, keep the walk of the chain trees, which gives `archived_dates` (read by `earlier_rows`, `candle.rs:240`, and kept as the replay's, `replay/attach_candles.rs:156`), and replace only the walk of all nine timeframes' trees with `is_file` probes of that date in each timeframe folder: that keeps the refusal text, which names the folders holding the day (`candle.rs:113-143`). Stock replays (`replay_day.rs:80-113`) follow the same way.

**Tests first.** `tests/unit/core/backtest/ohlc_replay.rs`, `a_replay_with_a_strategy_decodes_its_chain_file_once`: `open_index`, then `minute_day(Some(day))`; 1. It fails to compile first (`minute_day` gains the day); prove it by passing `None` once, which decodes the file 3 times as today. Guards: `golden_candle_replay.rs`, `ohlc_stock_replay.rs`, `candles/replay_day.rs`, `tests/integration/app/replays.rs`.

**Memory:** lower: one decode; one `ChainDay` held across the awaits instead of being read again. **Blast radius:** low to medium (`replay_day/build.rs`, `candle_replay.rs`, `candle_open.rs`, `replay/attach_candles.rs`). **Journeys:** `candleDay.spec.ts`, `replay.spec.ts`, `replayCharts.spec.ts`, `replayFit.spec.ts`. **Who:** cloud; local times a replay's open on the test stack.

## T21: candle catalogue headers from the kept expiries

**Today.** `candle_entry` (`catalogue/candles.rs:59-103`) calls `chain_header` once per chain day in range (`:121-126`): on submit (`http/run_ohlc.rs:154-175` → `catalogue.rs:193-209`), again in the job (`jobs/builder_work.rs:113,149` → `:173-194`), and per sweep wave call (`jobs/sweep_source.rs:93,107`), which is once per plain sweep and once per walk-forward window. The stock catalogue reads chain and futures headers too (`catalogue/candle_stocks.rs:104-115`, `:160-185`). About 2,000 header opens for NIFTY's whole range (audit). `ChainExpiries` (`http/chain_expiries.rs`) is keyed by (kind, name) only, reads 1MIN only and is never invalidated, but the catalogue can read another timeframe's folder (`candles/calendar.rs:68-85`).

**Change.** Core: `CandleInputs` (`catalogue/candles.rs:20-27`) gets `expiries: &'a dyn ChainExpiry`, with `trait ChainExpiry: Sync { fn expiry(&self, root: &Path, place: &Place) -> Option<Date>; }`, whose plain implementation calls `chain_header` (today's behaviour); used at `:121-126` and `candle_stocks.rs:104-115`, and the futures headers may take it too. App: `ChainExpiries` is keyed by the full `Place`, timeframe folder included, and checks (len, mtime), because a FYERS top-up rewrites files; it is passed to `Catalogues::on_candles` and `candle_catalogue_of`, and `Builder` holds the `Arc`.

**Tests first.** `tests/unit/core/catalogue/candles.rs`, `a_catalogue_built_twice_with_kept_expiries_reads_each_header_once`: `headers` 1 a day. It fails to compile first; prove it by bypassing the cache once. `tests/unit/app/http/chain_expiries.rs`, `a_rewritten_chain_file_is_read_again`: a changed len or mtime misses. Guards: `tests/unit/app/http/run_ohlc.rs`, `tests/integration/app/runs_ohlc_refused.rs`.

**Memory:** about 0.3 MiB for every NIFTY and SENSEX chain day (audit, estimate). **Blast radius:** low to medium (a core trait and app plumbing). **Journeys:** `sweepSetup.spec.ts`. **Who:** cloud; local times a candle run's submit.

## Only if measured

### T22: the minute-profile survey folded (`MinuteBook`)

After T13, a document with a minute profile (`spike()`, `iv_rank` on candles) still surveys every day first. Folding it: the recorder also works out each day's rows from the walked day before VIX is attached (rows never read VIX: `close_value`, `candles/iv.rs:115-126`, and `series_value`, `market_table/minutes.rs:114-131`), and `earlier_rows` at the first open whose read is not refused. Runners need the rows through `&'a` while they grow, so `DayRules.minute_rows` (`spec/strategy.rs:58`) becomes `enum MinuteRows<'a> { Flat(&'a [MinuteRow]), Book(&'a MinuteBook) }`, with `MinuteBook { earlier: OnceLock<Vec<MinuteRow>>, days: BTreeMap<Date, OnceLock<Vec<MinuteRow>>> }` keyed by every candidate date before the walk and filled through `&self` from the opener thread; `earlier_days` is rewritten over "each day's rows before today, newest first" and gives equal answers for both forms. The recorder's earlier pass checks `archive::halt::halted()`. Touches `Wave`, `Runner`, `DaySetup`, `DayRules`, `CandleDays`, `walk.rs:214,243`, `run_market.rs:343`, `MinuteDay` and `attach_candles.rs:155`; per-second keeps `Flat`. Test: `a_minute_profile_run_decodes_each_day_once` (`spike()` on 1m: run days 1, earlier days 1). Build only if R4 and R7 after T13 show the profiled survey's decode still matters.

### T23: hybrid trials grouped

Hybrid trials go through the same per-trial `simulated()` as candle trials (`candle_trials.rs:27-39`). Grouping them uses T12's machinery with a key that adds `run_source(input, &[doc])` (`Sources` is `Eq`, `clock/sources.rs:32-38`), the VIX origin, the named VIX sources and `trades_options`; per-second waves build their `Sources` from the union of documents (`days.rs:107`), and grouping by equality keeps each trial equal to its own run. The hybrid survey stays a pre-pass. Guards: `hybrid_trials.rs`, `hybrid_stock_trials.rs`, `runs_hybrid_sweeps.rs`. Build only if a hybrid sweep's job time on the test stack shows the per-trial walks dominate.

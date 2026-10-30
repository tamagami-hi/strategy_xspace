# The simulator: a plan

**Status: planned 2026-10-29 from the operator's decisions ENG-2 to ENG-5, ENG-7 to ENG-9, SPEC-4, SIM-1 to SIM-5, ANA-6, ANA-7 and VAL-3 ([decisions.md](../decisions.md)), the platform's PRJ-6 ([its decisions](../../plans/decisions.md)) and the market data library's BAR-3, BAR-4, REP-2 and SRC-6 ([its decisions](../../market_data/decisions.md)); revised the same day after the operator's second and third rounds (no user code, slippage and day filters applied after the run, the repo rate entered by the admin, no backtesting while the market is open, calendar DTE, slippage from the LTP) and after two readiness reviews. The mechanics below are the planning agent's build choices; the one open point is row 28 (schema-1 index days). The market facts (sessions, settlement, charges, lot sizes) come from [indian-market-costs-and-contracts.md](../../plans/reference/indian-market-costs-and-contracts.md), the options mathematics from [return-risk-and-regime-analytics.md](../reference/return-risk-and-regime-analytics.md) §8. Corrected 2026-10-30 for the platform's PRJ-9: the sessions, the charges and the expiry instant are the underlying's exchange's, from the one classifier (§2, §6, §8), and a run the catalogue cannot back is refused before it starts (§1, §6); a memory budget per run, met by holding each open day as shared, read-only columns (§2); and the run's one entry point, `backtest::run`, fixed for the parallel tracks (§1). Built for A4 (2026-10-31): `sim`, `costs` and `adjust`, in the "As built" paragraphs of §4, §6 and §10.** The simulator is the `clock`, `view`, `sim`, `costs`, `greeks` and `results` modules of `ssp-core` ([architecture](../../plans/next/architecture.md) §2). It runs builder strategies ([strategy-spec](strategy-spec.md)), the only kind there is (ENG-2), in runs, sweeps, walk-forwards and replays alike.

## 1. The loop

```
refuse the run, naming what is missing, if the catalogue cannot back its range             §6
for day in calendar.days(run.range):                         §2
    if not every source the strategy needs has the day: record day "no_data" (with the source); continue
    if an index chain the strategy needs is schema 1: record day "axis_untrusted"; continue     §2, row 28
    if the strategy is BTST or positional and a day filter fails (spec §3): record day "filtered"; continue
    clock.open(day)          the store, else the archive; day + 1 prefetched on another thread
    strategy.on_day_start(view)
    for t in clock.seconds(day, strategy.session):             each captured second, or each bar close
        view.advance(t)                                        §3: only data at or before t
        sim.fill_pending(t)                                    §4: orders decided at t - 1
        strategy.step(t, view, sim)                            spec §1 steps 2-7
        results.append(t)                                      §10
    sim.end_of_day(day)                                        settlement on expiry day, §9
    strategy.on_day_end(view)
results.close(); metrics.compute()                             the base view, §10
```

**An intraday strategy's day filters are not in this loop** (ANA-6): the run trades every day its other rules allow, stores each day's DTE, weekday, VIX and regime labels at its entry, and the filters are applied afterwards to the stored days (§10), so a changed filter never reruns the test. A BTST or positional strategy keeps its filters in the loop, because its open position changes what a later day does.

**The run's one entry point** is `ssp-core::backtest::run` ([architecture](../../plans/next/architecture.md) §2), which `ssp-app`'s `builder_run` job and `ssp-app check run` call. Its contract is fixed here before the tracks of [parallel-build](../../plans/next/parallel-build.md) code against it from both sides:

```rust
pub fn run(input: &RunInput, progress: &mut dyn FnMut(&Progress), stop: &AtomicBool)
    -> Result<RunSummary, RunError>
```

- **`RunInput`:** the version's document (`spec::Document`); the run's fields as `runs` holds them ([data-model](../../plans/next/data-model.md) §2: `date_from`, `date_to`, `data_mode`, `bar_timeframe`, `fill_model`, `capital_paise`, `include_untrusted_days`) and its brokerage plan's rows, or none; the archive's path (the store's too, from B2); the registry; the `tables` rows (sessions, holidays, lot sizes, charges, risk-free rates); the catalogue; and the folder to write, `runs/.<run_id>.partial/`.
- **What it does:** it refuses first what the catalogue cannot back (`RunError::NotBacktestable`, with its reasons, §6), then walks the loop above, writes the run's files of data-model §3 into the folder, the base view's `metrics.json` and `analysis/base/view/` among them, and returns. The caller renames the folder, marks the job done and queues the analysis in one transaction (architecture §3).
- **`progress`** is called at most once a second with `{days_done, days_total, pnl_paise}` (§7).
- **`stop`** is read between seconds: set by a cancel or by the market's open (PRJ-6), it ends the run with `RunError::Stopped`, and the caller removes the partial folder.
- **`RunSummary`:** the days traded, the days left out with their reasons (`no_data`, `axis_untrusted`), the base view's headline metrics, and the cost, brokerage, session and `risk_free_rates` rows it used (their ids), for `run.json` and the run's row.

**One trial is single-threaded and deterministic:** the same document, data, run settings and admin tables give bit-identical results (§11). Only data decoding runs elsewhere (the prefetch); a sweep's parallelism is across trials, never inside one. **A sweep's trials** run inside the `sweep` job on its thread pool, in waves that share each open day read-only within the job's memory budget (§2); each is a `runs` row of `kind = 'trial'` and writes fills, the daily table and trades, but no equity curve (§10).

## 2. Data modes, the calendar and the clock

**The three modes** (ENG-3, ENG-4) are **the run's**, not the document's: the run fields `data_mode` (`per_second`, `ohlc`, `hybrid`) and `bar_timeframe` (`null` in `per_second`; `1m` … `1d` otherwise). When a run is created, the series the document uses (the spec's §8, derived by `spec` from its expressions, its `check_on` settings and a breakout's source) are checked against them: `E_SERIES_FOR_MODE` (`bar()` in `ohlc` mode, `candles()` in `per_second` mode) and `E_BAR_TIMEFRAME` (a timeframe missing in `ohlc` or `hybrid`, or set in `per_second`).

| Mode | The clock steps on | Fills | Waits on |
| --- | --- | --- | --- |
| `per_second` | every captured second of the strategy's sources inside its session (REP-2) | at the next captured second's touch (§4) | nothing |
| `ohlc` | every close of a `bar_timeframe` candle from tickvault's candle files (BAR-2) | a decision at a candle's close fills at the next candle's open: candles carry no bid or ask, so there is no touch. **A stop or a target is a resting order from the moment its position fills** (an SL-M or a limit placed then), so a later candle that trades through it fills it at its level, or at that candle's open if the candle opened beyond it; nothing is priced before the order existed. A stop and a target both inside one candle count the stop first (the pessimistic reading) | BAR-4: until tickvault has written candle files and the reader is built against them, an OHLC run is refused with "no candle data" |
| `hybrid` | candle closes for the strategy's conditions, every captured second for stops, targets and fills | as `per_second` | BAR-4; a day with candles but no per-second data for the instrument is refused for that run ("no seconds"), never silently run as `ohlc` |

**The grid.** A frame's second is its `timestamp_unix_ms` floored to the second, in IST. The `archive` module applies one ordering rule to the archive and to tickvault's live file alike ([the market data library's reader](../../market_data/reference/tickvault-archive.md)): a source's frames (a day's segments merged) are **stably sorted by `timestamp_unix_ms`** (`sequence` resets when tickvault restarts, so it is never a sort key), and **within one second the last frame in that order is kept**, the others counted in the day's diagnostics. The frame keeps its own `timestamp_unix_ms`, which time to expiry uses (§8); the replay store keeps it per source beside each second (`ts_ms`). A second at which a source has no frame is a **gap** for that source: nothing is forward-filled (RULES.md rule 5). The view still holds that source's latest frame, **with its age** (§3), so a strategy can see it is old; the builder decides, checks risk and fills only on fresh frames (§4).

**Zero is no data.** tickvault writes `0` for a price it did not capture ([bin-structure-spec](../../market_data/reference/tickvault-archive.md), "a price of `0` means no data"). In `view`, **every price field equal to 0 is unknown**: `ltp`, `bid`, `ask`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`, a depth level's `bid_price` and `ask_price`, the chain's `spot_price` and `vix`. Quantities equal to 0 (`oi`, `volume`, `bid_qty`, `ask_qty`, `buy_quantity`, `sell_quantity`, order counts) stay values. Every rule reads prices through `view`, so an unknown price never marks a position, triggers a stop, resolves a premium rule, satisfies a `re_cost` wait, fills an order (§4) or enters IV (§8).

**The calendar** (`calendar` module) is built from the archive itself:

- **A day exists for a source** when its file exists: `INDICES/<underlying>/<date>.bin.zst`, `STOCKS/<date>.bin.zst`, `INDICES_FnO/<date>.bin.zst` (with `.pN` segments merged). The archive's folders differ by a day here and there ([survey](../../market_data/reports/2026-10-28/archive-survey.md) §2), so no common calendar is assumed.
- **Schema-1 index days are `axis_untrusted`** (row 28, the conservative reading). A schema-1 chain file carries its strike axis in the header, and tickvault measured frames whose real strikes no longer matched it: width changes on 8 of 15 NIFTY sessions, and on 2026-08-31 same-width slides that no check can see. The reader refuses a schema-1 frame whose vectors differ in length from the header axis; a run leaves every schema-1 index day out by default, records it as `axis_untrusted` on the day record and lists the dates, and no result counts it as a session (§10).
- **India VIX has one canonical source: NIFTY's chain file** of the day (the market data library's registry). Every underlying's strategy reads VIX from it, so a BANKNIFTY strategy and a NIFTY one see the same value at the same second. On a day with no NIFTY chain file, VIX is **unknown** for every strategy, unless the filter or expression names another chain file as its source (the spec's §3 and §8); it is never taken silently from another file.
- **A date is a trading day** when any source has it. A weekday that no source has is a holiday or a lost capture; the calendar lists those for the admin, and cannot tell them apart.
- **One expiry per index per day.** An index chain file holds one expiry, the nearest (tickvault's `find_nearest_expiry`), with ATM ± 50 strikes. So an option position always sits in the nearest expiry until that expiry settles; a strategy cannot trade the next expiry while the nearest is alive, nor a monthly while a weekly is nearer, nor a calendar spread. Positional strategies that enter at DTE *n* and exit by DTE 0 work; one that would hold across its expiry is settled on expiry day (§9) and warned at save (`W_ONE_EXPIRY`). On expiry day the file is the expiring chain, so DTE 0 exists: tickvault's `find_nearest_expiry` picks the nearest expiry on or after the trading date (`backend/app/chain/assembler.py`, `e >= today`); the build still checks `expiry_date == trading_date` on every expiry day's header and records any exception.
- **DTE** of a day is its chain's `expiry_date` minus the date, in **calendar days** (ENG-9): 0 on expiry day, so a weekly cycle runs from DTE 6 to 0. A DTE that falls on a weekend or a holiday belongs to no session, so a rule naming it matches no day.
- **Holidays are as the data shows them** for every archived day. The admin table `exchange_holidays` is read only for days the archive does not yet hold: today, for the market-hours rule (PRJ-6, §7), and dates after the archive's last day. An expiry moved by a holiday (NSE moves it to the previous trading day) needs no rule here: the calendar takes each day's expiry from its file's header. For reference, NSE's weekly NIFTY expiry is Tuesday and its monthlies the last Tuesday, for expiries on or after 2025-09-01; BSE's SENSEX weekly is Thursday, with a conflicting press report noted ([costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8).
- **The exchange's session is date-effective, never a constant.** F&O traded 09:15–15:30 until 2026-07-31 and 09:15–15:40 from 2026-08-03, when the Closing Auction Session began; from 2026-12-07 derivatives trade to 15:45, except expiring index contracts, which stop at 15:30 on their expiry day (SEBI, 2026-10-15; the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8 and "Changes inside the backtest window"). The calendar reads the times in force on each date from the admin table `market_sessions` (exchange, segment, normal open, normal close, the expiring index contracts' close, `effective_from`, `verified`, `source`), seeded from that reference, **for the underlying's exchange**, which the exchange classifier gives ([architecture](../../plans/next/architecture.md) §2, the platform's PRJ-9): a SENSEX or BANKEX strategy runs on BSE's `fo` rows, the other indices' on NSE's, and a stock's equity leg on NSE's `cm` rows. A strategy's own `session` (the spec's §2) is clamped to it, and the time exits, the settlement (§9) and the time to expiry (§8) all use it.

**The clock across days.** While day *d* replays, day *d + 1* is opened on a prefetch thread: read from the replay store if built, else decoded from the archive ([replay store plan](../../market_data/next/replay-store-plan.md) §3). The switch at the day's end is a pointer swap; its pause is measured against REP-1's target (under 100 ms).

**Memory: a budget per run, and the day held as columns.** `ssp-app` is capped at 1.25 GiB (1,280 MiB) and runs at most two builder jobs at once (`max_builder_jobs`, [architecture](../../plans/next/architecture.md) §6). **A builder job (a run, a sweep or a walk-forward) has 384 MiB:** at most two open days (the day replaying and the next, prefetched), each at most 160 MiB, and 64 MiB for everything else it holds (positions, pending orders, the results writer's buffers, the event log, a sweep's trial states). A1's `ChainDay` holds a day's raw bytes whole, and NIFTY's days are 442 to 585 MB raw (median 539, [A1's check](../../market_data/reports/2026-10-30/a1-decode.md)), so with the next day prefetched one run would hold about 1.2 GB and two would pass the cap. A3 replaces it, for every reader, with **`DayColumns`** (`ssp-core::archive::chain::day`), one source-day held as columns:

- **Only the columns the run reads,** both sides of each. `spec` derives them from the document as it derives its series: every fill reads `ltp`, `bid`, `ask`, `bid_qty` and `ask_qty` (SIM-1, SIM-2 and §4's displayed quantity), and an expression may add `oi` and `volume`, so a builder strategy reads 10 to 14 columns; example A reads 10. Each frame's own time, spot, VIX and strike axis are always kept.
- **Each cell in 4 bytes, exactly:** a price as `i32` paise, a quantity as `u32`. A value that does not fit is kept whole in a small table beside its column, by cell, so nothing is clipped or rounded, and a day's size is known before it is built: its frames (from the registry's day record) × (32 + strikes × columns × 4) bytes, plus its axes, stored once for each run of frames that share one.
- **Nothing repaired, nothing filled** (rule 5). The frames are the day's kept frames after the one ordering rule above, each with its own `timestamp_unix_ms`, spot, VIX and axis, never another frame's. A refused frame is not in it, a second without a frame has no row, and a price of 0 reads as unknown. It is A1's decoded day, smaller.
- **Built streaming:** each segment is read through zstd frame by frame and projected as it goes, so a day's raw bytes are never held whole.
- **Read-only and shared:** once built it never changes and is handed out as `Arc<DayColumns>` (`Send` and `Sync`), so the view holds a reference, never a copy, and a sweep's trials read one open day (below). The replay store (B2) fills the same type from its blocks, so the budget is the same from the store as from the archive.
- **Its size** for an index day of 23,100 frames of 101 strikes: 94 MB (90 MiB) with example A's 10 columns, 131 MB (125 MiB) with all 14; the longest day in the archive, 24,101 frames, is 137 MB (131 MiB) with 14. Every builder strategy's open day stays under 160 MiB, so two open days always fit the job.
- **A sweep shares its days.** Its trials advance in waves, day by day together: each open day is built once for the wave, with the columns any of its trials reads, read by all of them, and dropped when the last has finished it, while the next is prefetched. B7 fixes a wave's size from the measured state per trial within the job's 64 MiB, and the days held stay two whatever the number of trials. One trial is still single-threaded and deterministic (§1), so a wave changes no result.
- **Measured:** A3's tests check `DayColumns::heap_bytes()`, the sum of its allocations, against the formula above for every fixture day; A7's evidence records `ssp-app check run`'s peak resident memory (`VmHWM`, from `/proc/self/status`) and its largest open day's bytes, over every trusted NIFTY day, against these numbers (rule 19).

## 3. The view, and the look-ahead guard

The `view` module is the only door a strategy has to market data. At second *t* it shows:

| Visible at *t* | Not visible |
| --- | --- |
| every frame captured at or before *t*, each with its second; per source, the latest such frame and its **age** (*t* minus its second) | any frame after *t* |
| a derived bar whose last second is before *t* (§3, BAR-3) | the bar still forming at *t* |
| a broker candle whose close time (its open time plus its timeframe) is at or before *t* | a candle closing after *t* |
| every earlier trading day, whole | a later day, including a prefetched one |
| IV and Greeks computed from a visible frame (§8) | |

The prefetched day and the store's next blocks are held where the view cannot reach them until the clock gets there; the guard is the type, not a convention. Tests probe every accessor at each boundary (§11).

**Derived bars** (BAR-3), built from the LTP of each captured second:

- aligned to 09:15:00 IST: a `5m` bar covers 09:15:00–09:19:59, 09:20:00–09:24:59, …; seconds before 09:15:00 belong to no bar (they stay visible as seconds);
- open and close are the first and last captured LTP in the window, high and low over the captured LTPs;
- **volume** is the change in the day's cumulative volume between the bar's last captured second and the last captured second before the bar; an index has no volume, so its bars' volume is unknown, and a day's first bar with no earlier frame has volume unknown;
- a window with no captured second makes **no bar** (unknown, never a zero bar); a window missing seconds is flagged `gapped` with the count; the last bar of a day cut by the grid's end or the session is flagged `partial`;
- a bar becomes visible at the first second after its window (RULES.md rule 6).

**Warm-up.** An indicator over bars continues across days: a run reads as many earlier trading days as its longest lookback needs (read, never traded). When the archive has none, the indicator is unknown until enough bars have closed. The overnight gap is not bridged by any filled value.

## 4. Orders and fills

**Intents** (what the builder's steps decide):

| Intent | Fills |
| --- | --- |
| `market` | at the touch of the next captured second after the decision: a buy at the ask, a sell at the bid (SIM-1) |
| `limit { price_paise }` | at the touch of the first captured second after the decision whose touch is at or better than the limit; resting, no queue position modelled |
| `stop_market { trigger_paise, check_on }` | SL-M emulated: when the trigger is crossed (on LTP or the touch), it becomes `market` and fills one second later |

**The fill model is a run setting** (SIM-1): `next_touch` (decide at *t*, fill at *t + 1*'s bid or ask, the default a new run starts with), `same_touch` (at *t*'s bid or ask: no latency, optimistic), `ltp` (at the decision second's LTP: AlgoTest's, ignores the spread, the most optimistic), and `next_bar_open` in `ohlc` mode. A run's result names its model, and a result under `same_touch` or `ltp` is labelled optimistic.

**Gaps and empty touches.** If the second after the decision was not captured for the instrument's source, the order fills at the next captured second, and the fill records `fill_delay_seconds`. A touch of `0` is unknown (§2): no bid (or ask) means no fill at that second, and the order waits for the next captured second with one. **An exit never takes a price from before its decision.** If no second after the decision has a touch before the session's close in force, the order fills at the decision second's own touch when it had one (flagged `filled_at_decision_touch`); otherwise the position is flagged `unfilled_at_close`, is **not** filled, and is valued at the last LTP captured at or after the decision, or, with none, its P&L for the day is unknown and the day says why (rule 5). An option open at its expiry's close is settled instead (§9). None of these is hidden.

**Displayed quantity.** Options carry L1 bid and ask quantity; futures and stocks carry five levels. **The order fills in full at the touch**, and when its quantity exceeded the displayed quantity at that level, the fill is flagged `exceeded_displayed_qty` with the displayed quantity, so the result can show how often a strategy outran the book. Walking the five levels is not in v1.

**One pending order per leg.** A leg has at most one order waiting to fill. A leg whose exit is pending is no longer open: later steps in the same second (an overall stop, `square_off: complete`, a time exit) skip it, so no leg is exited twice; a leg whose entry is pending is not yet open, so no risk rule reads it.

**Order of events at a second:** fills in the order their orders were decided, then the strategy's steps (spec §1). An order on an instrument that has settled (§9) is refused with an event.

**As built (A4, `ssp-core::sim`, `next_touch` market orders on index options).** It reads an instrument's quote through `view` at a second exactly (a captured frame) or its latest. A decision keeps that second's LTP, bid and ask, each null when 0 or not captured; it is refused while the leg has an order pending (`pending`), and an exit must be the open position's opposite side and whole quantity (`wrong_side`, `wrong_quantity`: no partial exit in v1). Nothing fills at or after the session's close in force. At the close, an entry still waiting is dropped (`entry_unfilled`); an exit fills at its decision second's touch, with that second's timestamp; else its row is `unfilled_at_close`, valued at the last LTP captured at or after the decision, with its charges unknown, so the day's charges and net P&L are unknown; with no such LTP the trade has no exit and its P&L is unknown. The caller passes each order's lot (by the contract's expiry, `costs`) and India VIX at the decision, from its canonical source.

## 5. Slippage

Slippage has two parts, one measured inside the run and one applied after it.

**The spread and a second of delay, measured in the run (SIM-1, SIM-2).** Every fill stores its fill price, the decision second's LTP and the decision second's mid (bid + ask) / 2. Its **slippage** is the difference between the fill and the reference price, against the trader (a buy filled above, or a sell filled below, the reference is a positive cost), times the quantity, in paise. The reference is the decision second's LTP (SIM-2, the operator's answer to row 23); the mid is stored too and shown beside it as what the spread cost.

**The strategy's slippage percentage, applied after the run (SIM-3, ANA-6).** The percentage (`slippage_pct_ppb` of the run's adjustment, held in parts per billion: 0.5% is 5,000,000) is not part of the simulation. **The fills are stored without it.** When a run's results are read under an adjustment, `ssp-core`'s `results` module moves the premium of each fill in scope against the trader by the percentage: a sale's price becomes price × (1 − p), a purchase's price × (1 + p), the premium for an option and the traded price for a future or a stock. A shorted put sold at ₹100.00 with 0.5% is booked at ₹99.50. A moved price is kept exactly, in nano-paise (`price_paise × (10^9 ∓ p_ppb)`), like a charge's components (§6), and rounded to the paisa, against the trader, only in the day's totals. Each fill's charges (§6) are then recomputed on the moved price, by its trade date, since STT and the transaction charge are levied on the premium actually traded. Which fills are in scope is `slippage_scope` (SIM-3): `every_fill`, entries and exits, which a new run starts with, or `entry_only` or `exit_only`, chosen on the result like any adjustment. With the percentage unset, the result says "slippage % not set" (rule 7) and shows the net P&L without it.

**The percentage never changes a decision inside the run.** Stops, targets, trailing, lock-and-trail, re-entries at cost, momentum, MTM limits and daily limits all act on the simulated fills. So an MTM stop that the percentage would have pushed past its level is not triggered by it; every result read under a percentage says "risk limits acted on P&L before the slippage percentage". This is the price of changing the percentage without running the test again, and the operator chose it (SIM-3).

**The identity every result must satisfy**, checked by a test on every run and every adjustment:

```
P&L at the reference prices − slippage (SIM-2) − slippage percentage (SIM-3) − charges at the booked prices (§6) = net P&L
```

The P&L at fill prices already contains the measured slippage; the decomposition shows it, it does not charge it twice. With the percentage unset its line is shown as unset, and the charges are those of the fills.

**Levels are exact.** Every percentage, in the document and in an adjustment, is parsed from its decimal text (never through a binary float), has at most 7 decimal places, and is held in **parts per billion of one** (`ppb`: 25% is 250,000,000; 0.5% is 5,000,000; 12.345% is 123,450,000). A level such as entry × (1 + 25%) is compared as `price × 10^9 ≥ entry × (10^9 + 250,000,000)` in `i128`, never rounded; a moved premium (above) is held the same way, in nano-paise. Only the display rounds.

## 6. Charges and lot sizes

**The admin tables** (SIM-4; their rows in [data-model](../../plans/next/data-model.md) §2):

| Table | Columns |
| --- | --- |
| `lot_sizes` | `underlying`, `instrument_kind` (`index_option`, `index_future`, `stock_future`, `equity`; there are no stock options in the archive), `lot_size`, `first_expiry` (the first contract expiry it applies to), `verified`, `source`, `note` |
| `market_sessions` | as §2 |
| `charge_rates` | `exchange` (`NSE`, `BSE`), `instrument_kind` (`index_option`, `index_future`, `stock_future`, `equity_intraday`, `equity_delivery`), `component` (`stt`, `stt_on_exercise`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `ipft`, `clearing`, `gst`), `side` (`buy`, `sell`, `both`), `basis` (`premium_turnover`, `turnover`, `settlement_value`, `charges`), `rate_ppb` (parts per billion, an integer: 0.1% is 1,000,000), `applies_to` (for `gst`: the components it is levied on), `effective_from`, `verified`, `source` |
| `brokerage_plans` | `name` (e.g. a broker's flat plan), `instrument_kind`, `per_order_paise`, `pct_ppb`, `cap_paise`, `effective_from`, `verified`, `source`; date-effective like the other tables. A run names a plan (`runs.brokerage_plan_id`) or none |

The seed values come from [indian-market-costs-and-contracts.md](../../plans/reference/indian-market-costs-and-contracts.md), every row `verified = false` until the operator confirms it on the admin page.

**Per fill,** with turnover = price × quantity in paise: **every rate is looked up by the fill's trade date**, the row in force that day for its exchange (the underlying's, from the exchange classifier: `BSE` for SENSEX and BANKEX, `NSE` otherwise), kind and side, applied to its basis. The table's rows say which components an exchange levies on a kind: a component with no row at all for that exchange and kind is not one of its charges (the seed has no BSE IPFT row, since the reference §3 found none, and no clearing row anywhere). Rates do change inside a backtest's range: STT on an option sale went from 0.1% to 0.15% of premium, and on a future's sale from 0.02% to 0.05%, on 2026-04-01 (Finance Act 2026; the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §1), and NSE's transaction charge was restructured on 2026-03-01 (§2 there). GST applies to the sum of the components its row's `applies_to` names: brokerage, the exchange transaction charge, the SEBI fee and IPFT (§5 there). Stamp duty is on the buy side only (§4 there).

**Brokerage is per order** (each fill is one order), from the run's plan row in force on the trade date for the fill's instrument kind. With F = `per_order_paise`, P = `pct_ppb × turnover_paise` (nano-paise) and C = `cap_paise`, all of which may be null:

```
Q = P                      if C is null
Q = min(P, C × 10^9)       otherwise                   (the percentage part, capped)
brokerage = F × 10^9       if P is null                (a flat fee per order)
brokerage = Q              if F is null
brokerage = min(F × 10^9, Q)   if both are set         (Zerodha's futures rule: the lower of ₹20 and 0.03%)
```

A plan row with neither F nor P is refused when it is saved. **A run with no plan** books no brokerage, leaves it out of the GST base, and shows its net P&L labelled "excl. brokerage"; it is not an unknown, because the user chose it. With rates held in parts per billion, every published rate is an integer: NSE's ₹3,552.99 per crore on option premium is 355,299 ppb, SEBI's ₹10 per crore is 1,000 ppb, IPFT's ₹0.01 per crore is 1 ppb.

**Exact per fill, rounded per day.** Every component of every fill except GST is an exact integer in **nano-paise** (paise × 10^9): `rate_ppb × basis_paise`, an `i128` in Rust and a `decimal(38,0)` in Parquet. **GST** is computed on the **unrounded** sum of the components its row names, per day and exchange segment: `gst_ppb × Σ base_nano`, exact in units of 10^-18 paise (`i128`); each fill's `gst` column holds its share rounded up to the nano-paisa, for display only. **The day's total charges per segment** are the exact sum, **rounded up to the paisa** (against the trader), as a contract note's total would be. Contract notes round each line, and whether brokers round per trade or per day was not found (the reference §9), so this rounding is -unverified until the operator reconciles a run against a real contract note (the plan's gate).

**Exercise.** An index option settled in the money on expiry day (§9) pays `stt_on_exercise`, 0.15% from 2026-04-01, on the purchaser, instead of a sale's STT. Its base is ambiguous: NSE's definition says the intrinsic value, its procedure note says the settlement price. The table's row records which, and the reference §1 lists both.

**A missing row is unknown, not zero.** A fill dated before the earliest `effective_from` of a component has that component unknown, so the day's net P&L is unknown and the result says which component (rule 7). A run any of whose rows is unverified carries "charges from unverified rates" on its result.

**A run the admin tables cannot back is refused before it starts** (the platform's PRJ-9, rule 7). The catalogue ([architecture](../../plans/next/architecture.md) §2, [http-api](../../plans/next/http-api.md) §8) checks the run's range for every instrument kind its legs trade, and the run is refused with `422 not_backtestable` and each reason when: a component the table levies for the underlying's exchange and the kind has no row in force on the range's first day (`no_charge_rate`); a contract the range's days trade, whether or not it expires in the range (each options day's chain `expiry_date`, and from B3 each future listed on those days), has no lot size (`no_lot_size`); no session of the exchange's segment (`fo`, or `cm` for equity) is in force on the range's first day (`no_session`); the range holds no day of the instrument (`no_days`), or only days with an untrusted axis when the run did not ask for them (`no_trusted_days`, row 28); or the underlying has no classifier row (`unclassified`). Rows apply from their date until the next row of the same key, so a row in force on the first day is in force through the range. Nothing is filled in. The per-fill rule above still guards a fill the check could not foresee.

**Lot sizes are a property of the contract, not the date** (the reference §7): at a revision, old-lot and new-lot contracts trade side by side. Quantity is `lots × lot_size`, where the row is the one whose `first_expiry` is the latest on or before the **contract's expiry**, from `lot_sizes`, the authority (SIM-4). For example, NIFTY is 65 for contracts from the 2026-01-06 weekly. No index lot changed between 2026-07-23 and 2026-10-29, and SENSEX goes from 20 to 25 for January 2027 and later expiries. The archive records lot sizes for stocks and futures (`StockRef.lot_size`, `FutureRef.lot_size`); where it does, it is compared with the table and a disagreement is reported, never silently preferred. Stock lot sizes are read from the archive's headers and NSE's published file into the table, never typed (the reference §7). `lot_sizes` names the underlying alone, with no exchange. With no row for the contract, the leg cannot be resolved (`lot_size_unknown`), and a run whose days trade such a contract is refused before it starts (`no_lot_size`, above).

**The worked examples** of the reference §9 are reproduced by a `costs` test (§11).

**As built (A4, `ssp-core::costs`).** A fill is charged from its price in nano-paise, so a price the percentage moved (§5) is charged exactly too: each component is `rate_ppb × turnover` in units of 10^-18 paise and GST is in 10^-27 paise; a fill's columns hold each part rounded up to the nano-paisa (exact when the price is a whole paisa), and each exchange segment's day total is the exact sum rounded up to the paisa. A component is not levied when no row of the fill's side (or `both`) exists for its exchange and kind, or when its rows' basis is the settlement value (exercise, B4). **GST's base is the components its row's `applies_to` names, plus the brokerage:** `tables::ChargeComponent` has no brokerage, which the seed's `applies_to` lists, so the base adds it as the reference §5 says. A fill's result lists the rows it used, names each unknown component, and says when a row is unverified.

## 7. Runs and replays

**A run** (ENG-5) is a background job: it updates its job row's progress (days done of days total, the current day, the trades and the net P&L so far) **at most once a second**, and the dashboard reads that over server-sent events. It sends no frames.

**The hold-out** (VAL-3). A run, sweep or walk-forward of a strategy whose range touches a range locked in `holdouts` for that strategy and not yet spent is refused with `409 holdout_locked`; spending it is one run over the locked range, recorded once (the analytics plan §4).

**A replay** is one day, watched, holding one open day of the columns it shows and its strategy reads (§2), with no prefetch: at most 160 MiB of `ssp-app`'s cap. The user plays, pauses, steps, seeks and sets the speed: **1x, 2x, 5x, 10x, 30x, 60x** seconds of data per wall-clock second. The server advances the clock and pushes a **coalesced state at most three times a second** (ENG-5): at 60x, one state covers about 20 seconds of data. A state carries:

- the second it shows, the spot and its age, India VIX;
- the chain rows the dashboard asked for (a window of strikes around ATM, with LTP, bid, ask, OI, and IV and delta when asked);
- the strategy's positions and MTM, if one is attached;
- **every event since the previous state** (fills, stops, re-entries, unresolved legs), so nothing is lost by coalescing;
- the derived bars closed since the previous state, and the forming bar marked as forming (for the chart only; a strategy never sees it).

**Seeking with a strategy attached** re-runs the day from its start to the target second at full speed, since the strategy's state depends on its history; seeking without one jumps. A replay's strategy runs exactly as in a run, through the same steps.

**Not while the market is open** (PRJ-6). On a trading day (a weekday not listed in `exchange_holidays` for that exchange), from the open to the close in force in `market_sessions` on either exchange ([architecture](../../plans/next/architecture.md) §3, the platform's PRJ-8), nothing in this plan runs: no run, sweep, walk-forward or trial is started, a replay with a strategy attached is refused with the close it waits for ("backtesting resumes after today's close, 15:40"), and a job still running at the open is stopped and queued again with the reason `requeued_at_open`. A stopped run restarts from its first day after the close; a sweep keeps its finished trials and a walk-forward its finished folds, so they resume. A replay without a strategy, reading results and applying an adjustment (§10) stay available, since they read stored files and simulate nothing.

## 8. Greeks and IV

The `greeks` module (ENG-7) prices index options as **Black-76** through the `blackscholes` crate: its `Inputs` with `s` = the forward, `q = r`, `k` the strike, `t` the time to expiry, `p` the option price for IV, `sigma` the IV for Greeks. The formulas, the implied-forward practice and the IV solver are in [return-risk-and-regime-analytics.md](../reference/return-risk-and-regime-analytics.md) §8.

- **The forward** comes from put-call parity at the strike where |C − P| is smallest, using mids, in the same frame: F = K + e^(rT) × (C − P) (ENG-7, Cboe's rule, as [the risk reference](../reference/return-risk-and-regime-analytics.md) §8 describes; it usually is the ATM strike, and the build records how often it is not). A strike counts only when both sides have a usable mid; with none, F is unknown and so are that second's IV and Greeks.
- **Time to expiry** is **calendar time** (ENG-9): from the frame's own `timestamp_unix_ms`, the moment tickvault took the snapshot (not the grid's floored second), to the expiry instant, in milliseconds ÷ (365 × 86,400,000), which is what the crate's per-day theta assumes. The expiry **date** is the chain file's header `expiry_date`; the **expiry instant** is the close in force on that date from `market_sessions` (§2) for the contract's exchange (BSE's `fo` row for a SENSEX or BANKEX option, NSE's otherwise): 15:30 IST before 2026-08-03, 15:40 from then, and the expiring index contracts' 15:30 from 2026-12-07, as both exchanges' seeded rows have it. At or after it, T is not positive, and IV and Greeks are unknown.
- **The rate** (ENG-8) is the RBI repo rate the admin enters in the table `risk_free_rates` (`effective_from`, `rate_ppb`, `entered_by`, `entered_at`, `note`): the row in force on the frame's trading date, used as Black-76's continuous rate. The repo rate is quoted as a simple annual rate; for a 6-day term the difference from converting it is about 0.003 percentage point, so it is used as entered and the result says so. **With no row in force** for a day, that day's IV and Greeks are unknown, a delta strike rule leaves its leg unresolved with the reason `no_risk_free_rate`, and the day reports it once. A run's `run.json` lists the `risk_free_rates` rows it used (their ids, `effective_from` and rates); a rate entered or corrected later changes no finished run, which says which rates it used. The header's `risk_free_rate` is decoded (RULES.md rule 15) and kept in the registry's day record as `tickvault_rate` for comparison; nothing computes with it.
- **IV** is `calc_rational_iv` (Let's Be Rational, `f64`) on the mid, and only when bid > 0, ask > 0 and ask ≥ bid. With a missing bid or ask, a price below discounted intrinsic value or above its no-arbitrage bound, or an error from the crate, IV is **unknown** (rule 5; the reference §8), never clipped, and so is every Greek of that strike. The LTP is not used for IV in v1.
- **Greeks** (`calc_delta`, `calc_gamma`, `calc_theta` per day, `calc_vega`, `calc_rho`) come back as `f32` and are stored as `f64`; money never passes through them (SIM-5).
- Computed lazily, only when a strike rule (delta), an expression, the exposure metrics or the dashboard asks, and cached per frame and strike.

## 9. Positions, expiry settlement and P&L

**A position** is one entry of one leg (a re-entry opens a new one): its security id (SID-2), side, quantity, entry fill and, once closed, exit fill. **Realised P&L** is from fills; **MTM** marks an open position at its LTP at *t*, and when that LTP is old, at its last LTP with its age shown, never as a fill.

**Expiry settlement.** An index option still open at the close of its expiry day is cash-settled at the final settlement price: the closing value of the index, **by the rule in force on that date** (the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8):

| Expiry date | Official rule | The archive's proxy, flagged `approximate` |
| --- | --- | --- |
| until 2026-07-31 | closing prices from the VWAP of the last 30 minutes of the continuous session | **the 30-minute proxy:** the mean of the captured spot (`spot_price`, SRC-6) over the captured seconds in [15:00:00, 15:30:00), the last 30 minutes of the cash market's continuous session, which ended at 15:30 |
| 2026-08-03 to 2026-12-06 | closing prices from the Closing Auction Session | the last captured spot at or before the F&O close in force (15:40), since the auction's closing value is not captured |
| from 2026-12-07 | the VWAP of the constituents over the last 30 minutes of the continuous session, which ends at 15:30 when the auction moves to 15:30–15:40 | the 30-minute proxy over [15:00:00, 15:30:00), as the first row; the expiring index contracts stop trading at 15:30 the same day |

The 30-minute proxy averages the seconds captured in the window, gaps skipped (never filled), and records how many of its 1,800 seconds it had; with none, the settlement is unknown and the day says so. The archive holds none of the official values, so **every settlement is flagged `approximate` with its proxy named**; an admin table of official settlement prices may replace the proxy later. A long option in the money pays `stt_on_exercise` (§6). **A future open at its expiry settles on its underlying, not on its own price:** an index future on the same index proxy, a stock future on the same rule applied to the stock's captured LTP. Intraday strategies square off before this.

**Arithmetic.** Prices and P&L are integer paise (`i64`); every product (price × quantity, rate × turnover) is computed in `i128` and checked for overflow (SIM-5).

**Corporate actions** (splits, bonuses) change a stock's price and lot size; v1 does not adjust a position held across one, and flags a stock position that spans a day whose lot size changed.

## 10. Events and results

Each run writes, through the `results` module, the files [data-model](../../plans/next/data-model.md) §3 defines: fills (with touch, the decision second's LTP, bid and ask, the measured slippage, each charge component in nano-paise, `fill_delay_seconds` and the flags `exceeded_displayed_qty` with the displayed quantity, `filled_at_decision_touch`, `unfilled_at_close` and `approximate` for a settlement; **never the slippage percentage**, §5), positions and trades, a daily table, the equity curve (**one row per minute plus every second with a fill**, for a run; none for a sweep's trial, whose daily table is its series, VAL-1), and an event log (unresolved legs and why, filters, gaps waited, unfilled exits, settlements, every flag of this plan).

**The daily table** (`daily.parquet`) holds one row per day the run covered: gross and net P&L before any adjustment, the decomposition of §5, the day's status (`traded`, `no_trade`, `no_data`, `axis_untrusted`, and `filtered` only for a BTST or positional strategy's in-run filters), and the values an adjustment filters on: `dte_nearest`, `weekday`, `vix_open` (India VIX × 100 at the **first captured second at or after the session's open in force**, never a pre-open frame) and `vix_entry` (at the day's first entry second; null on a day with no entry), unknown when not captured, and `regime_labels` (each rule regime's label at the day's first entry second, computed only from data before that second: the analytics plan §6).

**As built (A4, `ssp-core::adjust`).** A view is applied to a run's stored fills, trades and days with the run's own charge and brokerage rows. A day a filter removes is named by the first filter it fails, in the order `excluded_dates`, `dte`, `weekdays`, `vix`, `regimes`, and counted once under that name; a DTE, VIX or regime label unknown where the filter reads it fails the filter (rule 5); the removed day is `filtered` in the view with its P&L columns 0. On the kept days each fill in the percentage's scope is booked at its moved price exactly, its percentage kept in nano-paise per trade and rounded up to the paisa per day, and every kept fill's charges are recomputed by `costs` at its booked price (an `unfilled_at_close` fill's stay unknown). The base view's settings are the strategy's own `filters` and `slippage.pct_of_premium`.

**Adjustments** (ANA-6, SIM-3). A run's results are always read through a view: the **base view** is the strategy's own `filters` and slippage percentage ([strategy-spec](strategy-spec.md) §3), and every later setting the user applies is a row of `run_adjustments` (`id`, `run_id`, `created_by`, `created_at`, `settings`, `trial_id`), whose `settings` are:

```json
{ "slippage_pct_ppb": 5000000, "slippage_scope": "every_fill",
  "vix": { "op": "above", "value_x100": 1500, "at": "entry" },
  "dte": [0, 1, 2], "weekdays": ["mon", "tue", "wed", "thu", "fri"],
  "excluded_dates": ["2026-08-15"], "regimes": { "vix_bucket": ["low", "mid"] } }
```

Any key may be `null` (no filter; the percentage unset). `vix.op` `above` keeps a day whose VIX is greater than the value and `below` one whose VIX is lower; a day exactly at the value, or with VIX unknown at that point, is not kept (rule 5), and the view counts the days each filter removed.

**The same day, after the run and inside it.** For the two paths to agree exactly, a filter means the same thing in both:

- **Filters known at the day's start** (`dte`, `weekdays`, `excluded_dates`, `vix` with `at: "day_open"`): a day that fails is **`filtered`**: inside the run the strategy does not trade it; after the run its trades are dropped.
- **Filters known at the entry** (`vix` with `at: "entry"`, `regimes`): evaluated **once, at the day's first entry decision**. A day whose first entry fails is **`filtered`**: inside the run the strategy stands aside for the rest of the day (no later entry is tried), and after the run the day's trades are dropped, which is the same day because nothing before the first entry depends on the filter. A day with **no entry** has nothing to evaluate and stays **`no_trade`** on both paths.
- **A `filtered` day counts as a flat day:** zero P&L in every series and ratio, and not traded in π, exactly like a `no_trade` day, because standing aside is part of the strategy; the view also reports how many days each filter removed. `no_data` and `axis_untrusted` days are gaps, excluded from every series (rule 5). A view is applied by `ssp-core`'s `adjust` module (the percentage and the filters over the stored fills and daily rows), and its metrics recomputed by `metrics`, at request time, with no simulation; the view's daily and trade tables are written to `runs/<run_id>/analysis/<adjustment_id|base>/view/` for the analysis job that follows (PY-2, [analytics-worker](analytics-worker.md)). **A filter applied after the run gives exactly what the same filter inside the run gives** for an intraday strategy, because a day's trades depend on no other day; a test proves it (§11). Each applied setting is recorded as a trial of the strategy's family (VAL-1, the analytics plan §4).

## 11. The tests that must exist

Written first, in `tests/unit/core/` (the hold-out's refusal and the market-hours hold, which go through the routes and the job queue, in `tests/integration/app/`), each guard watched failing with its fix undone (RULES.md rule 12):

- **Look-ahead** at every boundary: the second, a derived bar's close, a candle's close, the day's end, warm-up days, the prefetched day (unreadable until reached), Greeks from the visible frame only.
- **Fill timing:** a decision at *t* fills at *t + 1* under `next_touch`; at the next captured second across a gap, with its delay; never on a touch of 0; an exit with no later touch before the close fills at the decision second's touch or is `unfilled_at_close`, and never takes a price from before the decision.
- **Zero is no data:** every price field equal to 0 is unknown in `view` (a 0 LTP neither marks nor stops nor satisfies `re_cost`; a 0 bid fills nothing); a 0 quantity is a value.
- **Ordering:** two frames in one second keep the last after a stable sort by `timestamp_unix_ms`; a `sequence` reset does not reorder; the archive path and the live-file path give the same frames.
- **One pending order per leg:** a leg stop and an overall stop in the same second queue one exit for the leg; `square_off: complete` after a leg stop queues no second exit for it.
- **Schema-1 days:** a fixture schema-1 index day is `axis_untrusted`, left out of the run and listed; a schema-1 frame whose vectors differ in length from the header axis is refused.
- **Gaps:** no value forward-filled; a gap second is never a fill or a risk check for the builder.
- **Levels:** exact comparisons at the boundary (a price equal to the stop triggers it).
- **The decomposition identity** of §5 on every fill and every day, with the slippage percentage unset, set for every fill, and set for entries only.
- **The percentage moves no decision:** a run read at 0% and at 5% has identical fills, events and stop levels; only the booked prices, the charges and the net P&L differ, by the amounts worked out by hand.
- **A filter after the run equals the filter in the run:** for an intraday fixture strategy, the VIX (at the open and at the entry), DTE, weekday, excluded-date and regime filters applied as an adjustment give the same day statuses, fills and daily P&L as the same filters evaluated inside a test-only run, including a day with no entry (`no_trade` on both), a day whose first entry fails (`filtered` on both) and a range entry that would have entered later; a VIX exactly at the threshold, and an unknown VIX, are not kept; a `filtered` day counts as a zero day in the Sharpe ratio and as not traded in π.
- **The hold-out:** a run touching a locked, unspent range is refused with `409 holdout_locked`.
- **The rate:** the row of `risk_free_rates` in force on each date is used and listed in `run.json`; a date before the first row leaves IV and Greeks unknown and a delta leg unresolved with `no_risk_free_rate`; the header's `tickvault_rate` is never read by `greeks`.
- **Market hours:** a run, a sweep trial or a replay with a strategy is not started inside the session in force on a trading day, and is started on a holiday listed in `exchange_holidays` for both exchanges (the platform's PRJ-8); a job running at the open is stopped and requeued with `requeued_at_open`; a sweep resumes with its finished trials kept.
- **Charges** against the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §9, line by line, in two separate checks: the **unrounded** total in nano-paise, and the **day total rounded up to the paisa**. Example A (NIFTY lot 65, sell at ₹100, buy back at ₹80, on 2026-10-29, with the reference's ₹20-per-order brokerage plan) is **₹62.0251** unrounded and **₹62.03** as the day total, for a net P&L of ₹1,237.97; example B (one NIFTY futures lot bought and sold at ₹25,000) is **₹966.2155** unrounded and **₹966.22** as the day total. Across the 2026-04-01 STT change, the same trades on 2026-03-15 are ₹58.7751 and ₹478.7155 unrounded, proving the lookup by trade date. The brokerage formula for each of its four cases; a run with no plan labelled "excl. brokerage"; a missing rate makes the day unknown; an unverified row labels the run. **A SENSEX option fill** (the fixture day SENSEX 2026-10-29, [security-id-plan](../../market_data/next/security-id-plan.md) §3) is charged from BSE's rows: 325,000 ppb of premium for the exchange transaction charge and no IPFT, against NSE's 355,299 and 1 on a NIFTY fill, each worked out by hand in nano-paise.
- **Before a run:** a range the catalogue cannot back is refused with each reason of §6 (`no_charge_rate`, `no_lot_size`, `no_session`, `no_days`, `no_trusted_days`, `unclassified`), and nothing is simulated.
- **Resolution per underlying** (the platform's PRJ-9): the same document, only its `underlying.name` changed, run over NIFTY 2026-10-29, BANKNIFTY 2026-09-01 and SENSEX 2026-10-29, reads each underlying's own chain, fills under its own keys (SENSEX's `OPT:BFO:SENSEX:2026-10-29:8200000:CE` and `…:PE`), takes its own lot size and its exchange's charges and session (build-order A5).
- **Lot sizes:** looked up by the contract's expiry, not the trade date (a contract straddling a revision keeps its lot); the table's precedence and the disagreement report.
- **Sessions:** the close in force on each date for time exits, settlement and time to expiry (15:30 before 2026-08-03, 15:40 after), **of the underlying's exchange:** with session rows in which NSE's and BSE's `fo` closes differ, a SENSEX contract's expiry instant and time exit follow BSE's, a NIFTY one's NSE's.
- **Greeks:** against values computed independently (a frozen fixture from a separate Black-76 implementation, written out with its inputs), and unknown where it must be.
- **Settlement:** the 30-minute proxy over [15:00:00, 15:30:00) with a gap in it, the 15:40 proxy, the approximate flag, a future settled on its underlying, and the exercise STT.
- **Determinism:** the same inputs give byte-identical result files, across thread counts and across a store-backed and an archive-backed day (the store keeps each second's `timestamp_unix_ms`, so time to expiry is the same).
- **Example A** of [strategy-spec-examples.md](strategy-spec-examples.md), over fixture days built for it, gives the fills worked out by hand (the build's proof, the platform's PRJ-7).

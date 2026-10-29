# The simulator: a plan

**Status: planned 2026-10-29 from the operator's decisions ENG-2 to ENG-5, ENG-7, ENG-8, SPEC-4, SIM-1 to SIM-5 and ANA-6 ([decisions.md](../decisions.md)), the platform's PRJ-6 ([its decisions](../../plans/decisions.md)) and the market data library's BAR-3, BAR-4, REP-2 and SRC-6 ([its decisions](../../market_data/decisions.md)); revised the same day after the operator's second round (no user code, slippage and day filters applied after the run, the repo rate entered by the admin, no backtesting while the market is open). The mechanics below are the planning agent's build choices, each open point citing its row (23, 24, 26). The market facts (sessions, settlement, charges, lot sizes) come from [indian-market-costs-and-contracts.md](../../plans/reference/indian-market-costs-and-contracts.md), the options mathematics from [return-risk-and-regime-analytics.md](../reference/return-risk-and-regime-analytics.md) §8. Nothing is built.** The simulator is the `clock`, `view`, `sim`, `costs`, `greeks` and `results` modules of `ssp-core` ([architecture](../../plans/next/architecture.md) §2). It runs builder strategies ([strategy-spec](strategy-spec.md)), the only kind there is (ENG-2), in runs, sweeps, walk-forwards and replays alike.

## 1. The loop

```
for day in calendar.days(run.range):                         §2
    if not every source the strategy needs has the day: record day "no_data" (with the source); continue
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

**One trial is single-threaded and deterministic:** the same document, data, run settings and admin tables give bit-identical results (§11). Only data decoding runs elsewhere (the prefetch); a sweep's parallelism is across trials, never inside one.

## 2. Data modes, the calendar and the clock

**The three modes** (ENG-3, ENG-4):

| Mode | The clock steps on | Fills | Waits on |
| --- | --- | --- | --- |
| `per_second` | every captured second of the strategy's sources inside its session (REP-2) | at the next captured second's touch (§4) | nothing |
| `ohlc` | every close of a `bar_timeframe` candle from tickvault's candle files (BAR-2) | at the next candle's open: candles carry no bid or ask, so there is no touch; a stop and a target breached inside the same candle count the stop first (the pessimistic reading), at its level, or at the candle's open if the candle opened beyond it | BAR-4: until tickvault has written candle files and the reader is built against them, an OHLC run is refused with "no candle data" |
| `hybrid` | candle closes for the strategy's conditions, every captured second for stops, targets and fills | as `per_second` | BAR-4; a day with candles but no per-second data for the instrument is refused for that run ("no seconds"), never silently run as `ohlc` |

**The grid.** A frame's second is its `timestamp_unix_ms` floored to the second, in IST. If one source has two frames in one second, the later is kept and the duplicate counted in the day's diagnostics. A second at which a source has no frame is a **gap** for that source: nothing is forward-filled (RULES.md rule 5). The view still holds that source's latest frame, **with its age** (§3), so a strategy can see it is old; the builder decides, checks risk and fills only on fresh frames (§4).

**The calendar** (`calendar` module) is built from the archive itself:

- **A day exists for a source** when its file exists: `INDICES/<underlying>/<date>.bin.zst`, `STOCKS/<date>.bin.zst`, `INDICES_FnO/<date>.bin.zst` (with `.pN` segments merged). The archive's folders differ by a day here and there ([survey](../../market_data/reports/2026-10-28/archive-survey.md) §2), so no common calendar is assumed.
- **A date is a trading day** when any source has it. A weekday that no source has is a holiday or a lost capture; the calendar lists those for the admin, and cannot tell them apart.
- **One expiry per index per day.** An index chain file holds one expiry, the nearest (tickvault's `find_nearest_expiry`), with ATM ± 50 strikes. So an option position always sits in the nearest expiry until that expiry settles; a strategy cannot trade the next expiry while the nearest is alive, nor a monthly while a weekly is nearer, nor a calendar spread. Positional strategies that enter at DTE *n* and exit by DTE 0 work; one that would hold across its expiry is settled on expiry day (§9) and warned at save (`W_ONE_EXPIRY`). Whether the chain on expiry day is the expiring one (DTE 0) is checked in the build against the headers (`expiry_date == trading_date`) and recorded.
- **DTE** of a day is its chain's `expiry_date` minus the date, in **calendar days** (ENG-9): 0 on expiry day, so a weekly cycle runs from DTE 6 to 0. A DTE that falls on a weekend or a holiday belongs to no session, so a rule naming it matches no day.
- **Holidays are as the data shows them** for every archived day. The admin table `exchange_holidays` is read only for days the archive does not yet hold: today, for the market-hours rule (PRJ-6, §7), and dates after the archive's last day. An expiry moved by a holiday (NSE moves it to the previous trading day) needs no rule here: the calendar takes each day's expiry from its file's header. For reference, NSE's weekly NIFTY expiry is Tuesday and its monthlies the last Tuesday, for expiries on or after 2025-09-01; BSE's SENSEX weekly is Thursday, with a conflicting press report noted ([costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8).
- **The exchange's session is date-effective, never a constant.** F&O traded 09:15–15:30 until 2026-07-31 and 09:15–15:40 from 2026-08-03, when the Closing Auction Session began; from 2026-12-07 derivatives trade to 15:45, except expiring index contracts, which stop at 15:30 on their expiry day (SEBI, 2026-10-15; the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8 and "Changes inside the backtest window"). The calendar reads the times in force on each date from the admin table `market_sessions` (exchange, segment, normal open, normal close, the expiring index contracts' close, `effective_from`, `verified`, `source`), seeded from that reference. A strategy's own `session` (the spec's §2) is clamped to it, and the time exits, the settlement (§9) and the time to expiry (§8) all use it.

**The clock across days.** While day *d* replays, day *d + 1* is opened on a prefetch thread: read from the replay store if built, else decoded from the archive ([replay store plan](../../market_data/next/replay-store-plan.md) §3). The switch at the day's end is a pointer swap; its pause is measured against REP-1's target (under 100 ms).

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

**Gaps and empty touches.** If the second after the decision was not captured for the instrument's source, the order fills at the next captured second, and the fill records `fill_delay_seconds`. A touch of `0` is tickvault's "no data" sentinel: no bid (or ask) means no fill at that second, and the order waits for the next captured second with one. An exit that cannot fill before the session ends is filled at the last second with a touch and flagged; if the instrument had none all day, the position is valued at its last LTP and flagged `forced_at_ltp`. None of these is hidden.

**Displayed quantity.** Options carry L1 bid and ask quantity; futures and stocks carry five levels. **The order fills in full at the touch**, and when its quantity exceeded the displayed quantity at that level, the fill is flagged `exceeded_displayed_qty` with the displayed quantity, so the result can show how often a strategy outran the book. Walking the five levels is not in v1.

**Order of events at a second:** fills in the order their orders were decided, then the strategy's steps (spec §1). An order on an instrument that has settled (§9) is refused with an event.

## 5. Slippage

Slippage has two parts, one measured inside the run and one applied after it.

**The spread and a second of delay, measured in the run (SIM-1, SIM-2).** Every fill stores its fill price, the decision second's LTP and the decision second's mid (bid + ask) / 2. Its **slippage** is the difference between the fill and the reference price, against the trader (a buy filled above, or a sell filled below, the reference is a positive cost), times the quantity, in paise. The reference is the decision second's LTP (SIM-2, the operator's answer to row 23); the mid is stored too and shown beside it as what the spread cost.

**The strategy's slippage percentage, applied after the run (SIM-3, ANA-6).** The percentage (`slippage_pct_ppb` of the run's adjustment, held in parts per billion: 0.5% is 5,000,000) is not part of the simulation. **The fills are stored without it.** When a run's results are read under an adjustment, `ssp-core`'s `results` module moves the premium of each fill in scope against the trader by the percentage: a sale's price becomes price × (1 − p), a purchase's price × (1 + p), the premium for an option and the traded price for a future or a stock. A shorted put sold at ₹100.00 with 0.5% is booked at ₹99.50. A moved price is kept exactly, like a charge's components (§6), and rounded to the paisa, against the trader, only in the day's totals. Each fill's charges (§6) are then recomputed on the moved price, by its trade date, since STT and the transaction charge are levied on the premium actually traded. Which fills are in scope is `slippage_scope` (SIM-3): `every_fill`, entries and exits, which a new run starts with, or `entry_only` or `exit_only`, chosen on the result like any adjustment. With the percentage unset, the result says "slippage % not set" (rule 7) and shows the net P&L without it.

**The percentage never changes a decision inside the run.** Stops, targets, trailing, lock-and-trail, re-entries at cost, momentum, MTM limits and daily limits all act on the simulated fills. So an MTM stop that the percentage would have pushed past its level is not triggered by it; every result read under a percentage says "risk limits acted on P&L before the slippage percentage". This is the price of changing the percentage without running the test again, and the operator chose it (SIM-3).

**The identity every result must satisfy**, checked by a test on every run and every adjustment:

```
P&L at the reference prices − slippage (SIM-2) − slippage percentage (SIM-3) − charges at the booked prices (§6) = net P&L
```

The P&L at fill prices already contains the measured slippage; the decomposition shows it, it does not charge it twice. With the percentage unset its line is shown as unset, and the charges are those of the fills.

**Levels are exact.** A percentage is held as basis points; a level such as entry × (1 + 25%) is compared as `price × 10000 ≥ entry × (10000 + 2500)` in `i128`, never rounded. Only the display rounds.

## 6. Charges and lot sizes

**The admin tables** (SIM-4; their rows in [data-model](../../plans/next/data-model.md) §2):

| Table | Columns |
| --- | --- |
| `lot_sizes` | `underlying`, `instrument_kind` (`index_option`, `index_future`, `stock_future`, `equity`), `lot_size`, `first_expiry` (the first contract expiry it applies to), `verified`, `source`, `note` |
| `market_sessions` | as §2 |
| `charge_rates` | `exchange` (`NSE`, `BSE`), `instrument_kind` (`index_option`, `index_future`, `stock_future`, `equity_intraday`, `equity_delivery`), `component` (`stt`, `stt_on_exercise`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `ipft`, `clearing`, `gst`), `side` (`buy`, `sell`, `both`), `basis` (`premium_turnover`, `turnover`, `settlement_value`, `charges`), `rate_ppb` (parts per billion, an integer: 0.1% is 1,000,000), `applies_to` (for `gst`: the components it is levied on), `effective_from`, `verified`, `source` |
| `brokerage_plans` | `name` (e.g. a broker's flat plan), `instrument_kind`, `per_order_paise`, `pct_ppb`, `cap_paise`, `effective_from`, `verified`, `source`; a run chooses a plan, or none, which shows brokerage as unset |

The seed values come from [indian-market-costs-and-contracts.md](../../plans/reference/indian-market-costs-and-contracts.md), every row `verified = false` until the operator confirms it on the admin page.

**Per fill,** with turnover = price × quantity in paise: **every rate is looked up by the fill's trade date**, the row in force that day for its exchange, kind and side, applied to its basis. Rates do change inside a backtest's range: STT on an option sale went from 0.1% to 0.15% of premium, and on a future's sale from 0.02% to 0.05%, on 2026-04-01 (Finance Act 2026; the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §1), and NSE's transaction charge was restructured on 2026-03-01 (§2 there). GST applies to the sum of the components its row's `applies_to` names: brokerage, the exchange transaction charge, the SEBI fee and IPFT (§5 there). Stamp duty is on the buy side only (§4 there). Brokerage is per order, from the run's plan. With rates held in parts per billion, every published rate is an integer: NSE's ₹3,552.99 per crore on option premium is 355,299 ppb, SEBI's ₹10 per crore is 1,000 ppb, IPFT's ₹0.01 per crore is 1 ppb.

**Rounding.** Each component is kept exactly (a rational in paise) per fill. Contract notes round each line to the paisa, but whether brokers round per trade or per day was not found (the reference §9). The plan aggregates per day and per exchange segment, then rounds each component to the paisa; this is -unverified until the operator reconciles a run against a real contract note (the plan's gate).

**Exercise.** An index option settled in the money on expiry day (§9) pays `stt_on_exercise`, 0.15% from 2026-04-01, on the purchaser, instead of a sale's STT. Its base is ambiguous: NSE's definition says the intrinsic value, its procedure note says the settlement price. The table's row records which, and the reference §1 lists both.

**A missing row is unknown, not zero.** A fill dated before the earliest `effective_from` of a component has that component unknown, so the day's net P&L is unknown and the result says which component (rule 7). A run any of whose rows is unverified carries "charges from unverified rates" on its result.

**Lot sizes are a property of the contract, not the date** (the reference §7): at a revision, old-lot and new-lot contracts trade side by side. Quantity is `lots × lot_size`, where the row is the one whose `first_expiry` is the latest on or before the **contract's expiry**, from `lot_sizes`, the authority (SIM-4). For example, NIFTY is 65 for contracts from the 2026-01-06 weekly. No index lot changed between 2026-07-23 and 2026-10-29, and SENSEX goes from 20 to 25 for January 2027 and later expiries. The archive records lot sizes for stocks and futures (`StockRef.lot_size`, `FutureRef.lot_size`); where it does, it is compared with the table and a disagreement is reported, never silently preferred. Stock lot sizes are read from the archive's headers and NSE's published file into the table, never typed (the reference §7). With no row for the contract, the leg cannot be resolved (`lot_size_unknown`).

**The worked examples** of the reference §9 are reproduced by a `costs` test (§11).

## 7. Runs and replays

**A run** (ENG-5) is a background job: it updates its job row's progress (days done of days total, the current day, the trades and the net P&L so far) **at most once a second**, and the dashboard reads that over server-sent events. It sends no frames.

**A replay** is one day, watched. The user plays, pauses, steps, seeks and sets the speed: **1x, 2x, 5x, 10x, 30x, 60x** seconds of data per wall-clock second. The server advances the clock and pushes a **coalesced state at most three times a second** (ENG-5): at 60x, one state covers about 20 seconds of data. A state carries:

- the second it shows, the spot and its age, India VIX;
- the chain rows the dashboard asked for (a window of strikes around ATM, with LTP, bid, ask, OI, and IV and delta when asked);
- the strategy's positions and MTM, if one is attached;
- **every event since the previous state** (fills, stops, re-entries, unresolved legs), so nothing is lost by coalescing;
- the derived bars closed since the previous state, and the forming bar marked as forming (for the chart only; a strategy never sees it).

**Seeking with a strategy attached** re-runs the day from its start to the target second at full speed, since the strategy's state depends on its history; seeking without one jumps. A replay's strategy runs exactly as in a run, through the same steps.

**Not while the market is open** (PRJ-6). On a trading day (a weekday not in `exchange_holidays`), from the open to the close in force in `market_sessions`, nothing in this plan runs: no run, sweep, walk-forward or trial is started, a replay with a strategy attached is refused with the close it waits for ("backtesting resumes after today's close, 15:40"), and a job still running at the open is stopped and queued again. A stopped run restarts from its first day after the close; a sweep keeps its finished trials and a walk-forward its finished folds, so they resume. A replay without a strategy, reading results and applying an adjustment (§10) stay available, since they read stored files and simulate nothing.

## 8. Greeks and IV

The `greeks` module (ENG-7) prices index options as **Black-76** through the `blackscholes` crate: its `Inputs` with `s` = the forward, `q = r`, `k` the strike, `t` the time to expiry, `p` the option price for IV, `sigma` the IV for Greeks. The formulas, the implied-forward practice and the IV solver are in [return-risk-and-regime-analytics.md](../reference/return-risk-and-regime-analytics.md) §8.

- **The forward** comes from put-call parity at the strike where |C − P| is smallest, using mids, in the same frame: F = K + e^(rT) × (C − P) (ENG-7, Cboe's rule, as [the risk reference](../reference/return-risk-and-regime-analytics.md) §8 describes; it usually is the ATM strike, and the build records how often it is not). A strike counts only when both sides have a usable mid; with none, F is unknown and so are that second's IV and Greeks.
- **Time to expiry** is **calendar time** (ENG-9): from the frame's own `timestamp_unix_ms`, the moment tickvault took the snapshot (not the grid's floored second), to the expiry instant, in milliseconds ÷ (365 × 86,400,000), which is what the crate's per-day theta assumes. The expiry **date** is the chain file's header `expiry_date`; the **expiry instant** is the close in force on that date from `market_sessions` (§2): 15:30 IST before 2026-08-03, 15:40 from then, and the expiring index contracts' 15:30 from 2026-12-07. At or after it, T is not positive, and IV and Greeks are unknown.
- **The rate** (ENG-8) is the RBI repo rate the admin enters in the table `risk_free_rates` (`effective_from`, `rate_ppb`, `entered_by`, `entered_at`, `note`): the row in force on the frame's trading date, used as Black-76's continuous rate. The repo rate is quoted as a simple annual rate; for a 6-day term the difference from converting it is about 0.003 percentage point, so it is used as entered and the result says so. **With no row in force** for a day, that day's IV and Greeks are unknown, a delta strike rule leaves its leg unresolved with the reason `no_risk_free_rate`, and the day reports it once. A run records the rate it used (`runs.risk_free_ppb`); a rate entered or corrected later changes no finished run, which says which rate it used. The header's `risk_free_rate` is decoded (RULES.md rule 15) and kept in the registry's day record as `tickvault_rate` for comparison; nothing computes with it.
- **IV** is `calc_rational_iv` (Let's Be Rational, `f64`) on the mid, and only when bid > 0, ask > 0 and ask ≥ bid. With a missing bid or ask, a price below discounted intrinsic value or above its no-arbitrage bound, or an error from the crate, IV is **unknown** (rule 5; the reference §8), never clipped, and so is every Greek of that strike. The LTP is not used for IV in v1.
- **Greeks** (`calc_delta`, `calc_gamma`, `calc_theta` per day, `calc_vega`, `calc_rho`) come back as `f32` and are stored as `f64`; money never passes through them (SIM-5).
- Computed lazily, only when a strike rule (delta), an expression, the exposure metrics or the dashboard asks, and cached per frame and strike.

## 9. Positions, expiry settlement and P&L

**A position** is one entry of one leg (a re-entry opens a new one): its security id (SID-2), side, quantity, entry fill and, once closed, exit fill. **Realised P&L** is from fills; **MTM** marks an open position at its LTP at *t*, and when that LTP is old, at its last LTP with its age shown, never as a fill.

**Expiry settlement.** An index option still open at the close of its expiry day is cash-settled at the final settlement price: the closing value of the index, **by the rule in force on that date** (the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §8):

| Expiry date | Official rule | The archive's proxy, flagged `approximate` |
| --- | --- | --- |
| until 2026-07-31 | closing prices from the VWAP of the last 30 minutes of the continuous session | the time-average of the captured spot (`spot_price`, SRC-6) over the last 30 minutes before the session's close |
| 2026-08-03 to 2026-12-06 | closing prices from the Closing Auction Session | the last captured spot at or before the session's close in force (15:40), since the auction's closing value is not captured |
| from 2026-12-07 | the VWAP of the constituents over the last 30 minutes of the continuous session | as the first row |

The archive holds none of these official values, so **every settlement is flagged `approximate` with its proxy named**; an admin table of official settlement prices may replace the proxy later. A long option in the money pays `stt_on_exercise` (§6). An index or stock future open at its expiry settles by the same rule, its proxy taken from its own captured LTP. Intraday strategies square off before this.

**Arithmetic.** Prices and P&L are integer paise (`i64`); every product (price × quantity, rate × turnover) is computed in `i128` and checked for overflow (SIM-5).

**Corporate actions** (splits, bonuses) change a stock's price and lot size; v1 does not adjust a position held across one, and flags a stock position that spans a day whose lot size changed.

## 10. Events and results

Each run writes, through the `results` module, the files [data-model](../../plans/next/data-model.md) §3 defines: fills (with touch, reference LTP and mid, the measured slippage, each charge component, flags; **never the slippage percentage**, §5), positions and trades, a daily table, the MTM curve (every second for a single run; daily only for a sweep's trials, VAL-1), and an event log (unresolved legs and why, filters, gaps waited, forced exits, settlements, every flag of this plan).

**The daily table** (`daily.parquet`) holds one row per day the run covered: gross and net P&L before any adjustment, the decomposition of §5, the day's status (`traded`, `no_trade`, `no_data`, and `filtered` only for a BTST or positional strategy's in-run filters), and the values an adjustment filters on: `dte_nearest`, `weekday`, `vix_open` and `vix_entry` (India VIX × 100 at the day's first captured second and at the day's first entry second, unknown when not captured), and `regime_labels` (each rule regime's causal label at the entry second, the analytics plan §6).

**Adjustments** (ANA-6, SIM-3). A run's results are always read through a view: the **base view** is the strategy's own `filters` and slippage percentage ([strategy-spec](strategy-spec.md) §3), and every later setting the user applies is a row of `run_adjustments` (`id`, `run_id`, `created_by`, `created_at`, `settings`, `trial_id`), whose `settings` are:

```json
{ "slippage_pct_ppb": 5000000, "slippage_scope": "every_fill",
  "vix": { "op": "above", "value_x100": 1500, "at": "entry" },
  "dte": [0, 1, 2], "weekdays": ["mon", "tue", "wed", "thu", "fri"],
  "excluded_dates": ["2026-08-15"], "regimes": { "vix_bucket": ["low", "mid"] } }
```

Any key may be `null` (no filter; the percentage unset). `vix.op` `above` keeps a day whose VIX is greater than the value and `below` one whose VIX is lower; a day exactly at the value, or with VIX unknown at that point, is excluded (rule 5), and the view counts the days each filter removed. A view's metrics are recomputed by `results` and `metrics` from the stored fills and daily rows at request time, with no simulation; the view's daily and trade tables are written to `runs/<run_id>/analysis/<adjustment_id|base>/view/` for the analysis job that follows (PY-2, [analytics-worker](analytics-worker.md)). **A filter applied after the run gives exactly what the same filter inside the run gives** for an intraday strategy, because a day's trades depend on no other day; a test proves it (§11). Each applied setting is recorded as a trial of the strategy's family (VAL-1, the analytics plan §4).

## 11. The tests that must exist

Written first, in `tests/core/`, each guard watched failing with its fix undone (RULES.md rule 12):

- **Look-ahead** at every boundary: the second, a derived bar's close, a candle's close, the day's end, warm-up days, the prefetched day (unreadable until reached), Greeks from the visible frame only.
- **Fill timing:** a decision at *t* fills at *t + 1* under `next_touch`; at the next captured second across a gap, with its delay; never on a touch of 0.
- **Gaps:** no value forward-filled; a gap second is never a fill or a risk check for the builder.
- **Levels:** exact comparisons at the boundary (a price equal to the stop triggers it).
- **The decomposition identity** of §5 on every fill and every day, with the slippage percentage unset, set for every fill, and set for entries only.
- **The percentage moves no decision:** a run read at 0% and at 5% has identical fills, events and stop levels; only the booked prices, the charges and the net P&L differ, by the amounts worked out by hand.
- **A filter after the run equals the filter in the run:** for an intraday fixture strategy, the VIX, DTE, weekday, excluded-date and regime filters applied as an adjustment give the same kept days, fills and daily P&L as the same filters evaluated inside a test-only run; a VIX exactly at the threshold, and an unknown VIX, are excluded.
- **The rate:** the row of `risk_free_rates` in force on each date is used; a date before the first row leaves IV and Greeks unknown and a delta leg unresolved with `no_risk_free_rate`; the header's `tickvault_rate` is never read by `greeks`.
- **Market hours:** a run, a sweep trial or a replay with a strategy is not started inside the session in force on a trading day, and is started on a holiday in `exchange_holidays`; a job running at the open is stopped and requeued; a sweep resumes with its finished trials kept.
- **Charges** against the [costs reference](../../plans/reference/indian-market-costs-and-contracts.md) §9, line by line, unrounded: example A (NIFTY lot 65, sell at ₹100, buy back at ₹80, on 2026-10-29) totals **₹62.0251**, with a net P&L of ₹1,237.97; example B (one NIFTY futures lot bought and sold at ₹25,000) totals **₹966.2155**. Across the 2026-04-01 STT change, the same trades on 2026-03-15 total ₹58.7751 and ₹478.7155, proving the lookup by trade date. A missing rate makes the day unknown; an unverified row labels the run.
- **Lot sizes:** looked up by the contract's expiry, not the trade date (a contract straddling a revision keeps its lot); the table's precedence and the disagreement report.
- **Sessions:** the close in force on each date for time exits, settlement and time to expiry (15:30 before 2026-08-03, 15:40 after).
- **Greeks:** against values computed independently (a frozen fixture from a separate Black-76 implementation, written out with its inputs), and unknown where it must be.
- **Settlement:** the approximate flag and the exercise STT.
- **Determinism:** the same inputs give byte-identical result files, across thread counts and across a store-backed and an archive-backed day.
- **Example A** of [strategy-spec-examples.md](strategy-spec-examples.md), over fixture days built for it, gives the fills worked out by hand (the build's proof, the platform's PRJ-7).

# E37: our own IV on candle days

The operator's decision of 2026-12-29: SRC-16 as replaced that day, and ENG-57 (`docs/records/decisions.json`). Track `whatif`. Task 4 is the main session's.

## Why

FYERS saves an IV and a delta with each option's minute. On days before 2025 the time that saved IV counts to the expiry is not the time to 15:30, so on an expiry day it is far too low, and the more so the later in the day. The replay and the simulator put that IV into our own formula with the right time left. A straddle sold at this second then showed a profit at the index's own level that nobody had earned, and the chain, the at-the-money IV line and the payoff could tell three volatilities for one option.

What if never reads the saved IV (ENG-56). A run, a sweep, a hold-out and a replay's strategy keep the user's choice of IV form and delta: **no backtest's trades or profit change.**

## Task 1: the replay and the simulator on our own IV on candle days

One place works it out: `candles::close_greeks::own_greeks` in `ssp-core`, on the closes of the minute that holds the second.

- **The forward** is the one `greeks::frame_pricing_by` finds from the closes by put-call parity, as on a day of the archive from the mids; no longer the spot carried at the repo rate.
- **The IV** is the option's own, by Black-76 at that forward, the repo rate in force and the time to 15:30.
- **An option whose close holds no volatility** (at or under what it is worth exercised, at or over its upper bound, or none that fits) takes the IV of the other side of its strike, which put-call parity makes the same number, and its delta follows. It is marked: `iv_other_side` in the answers, "pe" on a call and "ce" on a put on the page.
- **Where the other side has none either,** the IV stays unknown, with the option's own cause. An option that did not trade in the minute takes nothing from the other side. FYERS' figure is never shown in its place.

Five readers take it from there, so they tell one IV and one delta for one option at one minute: the chain (`replay/candle_series.rs`), the lines `atm_iv`, `ce_iv` and `pe_iv` (`replay/candle_bars.rs`), the payoff with its chance of profit and the book's Greeks (`replay/payoff_market.rs`), and through `Market::of_candles` a leg's delta stop and target and a delta alert.

**Unchanged:** `side_greeks`, for a run's `candles.delta` form `fyers` and for the market data API, which goes on handing on what FYERS saved; `spec::candle_iv` and `spec::candle_delta`, a run's own readers. A run's own delta does not take the other side. An option that did not trade in the minute says so, `no_quote`.

**Tests:** a made-up expiry afternoon of 2022 whose saved IV is far below the right one (`tests/support/expiry_afternoon.rs`): a straddle sold at that second shows 0 at the index's level; the chain, the at-the-money line, the payoff, the stop and the alert tell one figure; an option that ours cannot price says why.

## Task 2: the split of a run's profit on our own IV

The split of a holding's profit into the index, time and volatility (`ssp-core::exposure`) prices each holding at its entry's and its exit's IV. On candles that is ours at each minute's close, whatever IV form the run has, and also for a run that has none. Where an option's close holds no volatility it takes the other side's, as the chain does: a deep leg on an expiry day would otherwise leave the whole run's split unknown. The one that read the minutes writes down whose IV they stand on, in the split's own file, and the page marks a split that was made before and offers to make it again. Control: a run that decides on the IV and the delta of its form, FYERS' and ours, equals its golden, recorded before this track (`ohlc_reads_fyers.json`, `ohlc_reads_black76.json`).

## Task 3: the page says what each choice on candle data does

The setup's IV form, delta, candle path, slippage and bar timeframe each say in a sentence what they change, with a warning beside FYERS' IV on expiry days before 2025, which FYERS' delta does not need. The note on fills says of each kind of order where it fills on candles, as the engine does it. The choices themselves stay as they are.

## Task 5: the user chooses whose IV a run keeps at each entry

ENG-57: a choice of its own beside the delta, ours at the moment of the entry preselected, or FYERS' own of the last closed minute. It changes the figure that is kept and no trade, fill or profit.

- **`candles.entry_iv`**, `own` or `fyers`, in a run, a sweep, a walk-forward, a hold-out's spend and a replay that follows a strategy. A new request without it takes `own`; a run stored without it reads as before.
- **It does not hang on the IV form.** That one also decides how often an entry rule is looked at, so a user would move the entries only to see another figure.
- **`own`** is Black-76 at the entry's own frame, also for a run without an IV form. **`fyers`** is the last minute that had closed at the entry: the entry's own minute was not over, and its figure would be a look ahead.
- **The page** asks it beside the delta, says that no trade changes with it, warns beside FYERS' as task 3 does, and a finished run names whose IV it kept.
- **Tests:** the fills, the trades, the days and the events are the same bytes with either choice and with none, under each IV form (`tests/unit/core/backtest/ohlc_entry_iv.rs`).

## Left out

Refusing FYERS' IV before 2025, and parting the IV form from how often entries are looked at: both would change what a stored run means.

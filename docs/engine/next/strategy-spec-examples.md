# The strategy builder's document: worked examples

**Status: planned 2026-10-29, and revised the same day for SPEC-4 (the entry at a time or within a range), SIM-3 and ANA-6 (the slippage percentage and an intraday strategy's filters applied after the run) and ENG-3 (the data mode is the run's: both examples run with `data_mode: "per_second"`); §10 of [strategy-spec.md](strategy-spec.md), split out to keep that file within RULES.md rule 14's size. Example A runs in A5's tests (2026-10-31, [the engine's build log](../build-log.md) A5) over fixture days built for it in `tests/fixtures/examples/`: 2026-10-26 carries this walk-through's prices, with its stops at their exact levels, and 2026-10-28 an overall stop. Every fill is worked out by hand in the test. Example B runs in B5's tests (`8aaf201`, `tests/unit/core/backtest/example_b.rs`) from `tests/fixtures/examples/example_b.json`, this file's document verbatim, over four `INDICES_FnO` days written with tickvault's codec in `tests/fixtures/examples/matrix-runs/example-b/`: 2026-10-27 and 2026-10-28 are its warm-up, and 2026-10-29 and 2026-10-30 its run (below).** Two complete documents, valid against the spec, and how each evaluates second by second. **The prices in the walk-throughs are illustrative, not read from the archive**; the build turns each walk-through into a test whose expected values come from a fixture day it constructs (RULES.md rule 12: a fixture written from the code's own belief proves nothing, so the expected fills are worked out by hand from the fixture's prices).

## A. A NIFTY short straddle with leg stop-losses and re-entry at cost

The strategy the build proves the engine on first (the platform's PRJ-7), from the builder to the dashboard, run with `data_mode: "per_second"`. It uses the overall MTM stop, a swept parameter, `no_reentry_after`, `check_on`, `selection_price` and `on_unresolved_leg`, so the build's first builder milestone covers each of them.

```json
{
  "schema_version": 1,
  "name": "NIFTY 09:20 short straddle, SL 25%, re-entry at cost once",
  "description": "Sell the ATM call and put at 09:20; each leg stops at +25%; a stopped leg re-enters once if its price comes back to its entry; everything exits at 15:15.",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "sl_pct": { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } }
  },
  "timing": {
    "entry": { "at": "09:20:00" },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:30:00"
  },
  "filters": {
    "dte": [0, 1, 2, 3, 4, 5, 6],
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "ce_short",
      "instrument": { "type": "option", "side": "CE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    },
    {
      "id": "pe_short",
      "instrument": { "type": "option", "side": "PE" },
      "action": "sell",
      "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": {
        "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 1 },
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    }
  ],
  "lazy_legs": [],
  "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
  "overall_risk": {
    "stop_loss": { "type": "mtm", "value_paise": -600000 },
    "target": null, "trailing": null, "lock_and_trail": null,
    "daily_limits": null, "hybrid_stop_loss": null,
    "check_on": { "type": "ltp" }
  },
  "overall_reentry": null,
  "entry": { "type": "at_time" },
  "exit_conditions": [],
  "slippage": { "pct_of_premium": 0.5 }
}
```

**A day, second by second** (illustrative prices; strike step 50):

| Second | Step (spec §1) | What happens |
| --- | --- | --- |
| first captured second, e.g. 09:07:41 | day start | The day's DTE from its chain's `expiry_date` (the simulator's §2) is, say, 1 (calendar days, ENG-9), and is stored on the day. The DTE filter is not applied here: the strategy is intraday, so the run trades every day and the filter 0–6 is the base view, applied after the run (ANA-6). Nothing is decided before `session.start`, and the day's `vix_open` is read at the first captured second at or after 09:15:00, never from this pre-open frame. |
| 09:20:00 | 6, entry | `timing.entry` is `at` 09:20:00, and the second was captured. The frame of 09:20:00 shows spot ₹24,987.35; ATM is the listed strike nearest it, 25,000. Both legs resolve on that frame's own axis (rule 5); both LTPs are known. Two sell orders are decided at 09:20:00. |
| 09:20:01 | 1, fill | Each fills at 09:20:01's bid (SIM-1): CE 25000 at ₹101.40, PE 25000 at ₹96.85. Slippage against 09:20:00's LTPs (CE ₹101.70, PE ₹97.10) is reported per fill (SIM-2). The 0.5% of premium (SIM-3) is not part of the run: it is applied after it, to the stored fills (the simulator's §5), so it moves neither these prices nor the stops. Stops are set from the fill prices: CE ₹126.75, PE ₹121.0625, which is never rounded: a level is compared exactly in integer arithmetic (the simulator's §5), and only the display rounds it. |
| each second after | 2, 3, 4 | MTM; the CE's and the PE's LTP against their stops; the MTM against −₹6,000. |
| 11:42:17 | 3, leg risk | The CE's LTP is ₹126.80 ≥ ₹126.75: an exit is decided. `square_off` is `partial`, so only the CE exits. Its re-entry (`re_cost`, once) starts waiting. |
| 11:42:18 | 1, fill | Bought back at 11:42:18's ask, say ₹127.10 (worse than the stop: slippage again reports it). |
| 13:05:44 | 5, re-entry | The same contract, CE 25000, trades at ₹101.35 on its LTP (its `check_on`), at or below the fill of its first entry of the day, ₹101.40: a sell is decided. `re_cost` re-enters the same contract, not a new ATM. Before `no_reentry_after`, so allowed; `max_count` is now used up. |
| 13:05:45 | 1, fill | Sold at 13:05:45's bid; a new stop at +25% of this fill. |
| 15:15:00 | 7, time exit | `exit_time`: both open legs' exits are decided. |
| 15:15:01 | 1, fill | Both bought back at 15:15:01's ask. If 15:15:01 was not captured, both fill at the next captured second and the gap is reported (the simulator's §4). |

The run's result for the day holds four fills on the CE and two on the PE, each with its touch price, its decision-second LTP, its measured slippage and its charges (SIM-4), and the day's P&L in paise. Read under the base view, each fill's premium is then moved 0.5% against the trader (the CE's first sale is booked at ₹100.893, about ₹100.89, instead of ₹101.40) and its charges recomputed; set to 0.25% on the result, the same run is read again, with no rerun.

## B. A NIFTY futures EMA crossover on 5-minute derived bars, with an ATR stop

```json
{
  "schema_version": 1,
  "name": "NIFTY futures EMA 9/21 on 5m, ATR stop",
  "description": "Buy one lot of the current NIFTY future when EMA 9 crosses above EMA 21 on 5-minute bars built from the seconds; stop at 2 ATR; exit on the cross back or at 15:15.",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {
    "fast":     { "value": 9 },
    "slow":     { "value": 21, "sweep": { "values": [21, 34, 55] } },
    "atr_mult": { "value": 2, "sweep": { "from": 1.5, "to": 3, "step": 0.5 } }
  },
  "timing": {
    "entry": { "between": ["09:45:00", "14:45:00"] },
    "exit_time": "15:15:00",
    "no_reentry_after": "14:45:00"
  },
  "filters": {
    "dte": null,
    "weekdays": null,
    "vix": null,
    "regimes": null,
    "excluded_dates": null
  },
  "legs": [
    {
      "id": "fut_long",
      "instrument": { "type": "future", "slot": "current" },
      "action": "buy",
      "lots": 1,
      "strike": null,
      "risk": {
        "stop_loss": {
          "type": "expr_at_entry",
          "expr": "param(\"atr_mult\") * atr(bar(future(\"current\"), \"5m\"), 14)",
          "as": "points"
        },
        "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
        "check_on": { "type": "ltp" }
      },
      "reentry": null,
      "momentum": null,
      "on_stop_loss": { "open_lazy": [] },
      "on_target": { "open_lazy": [] }
    }
  ],
  "lazy_legs": [],
  "leg_settings": { "square_off": "complete", "trail_to_breakeven": null },
  "overall_risk": null,
  "overall_reentry": null,
  "entry": {
    "type": "condition",
    "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_above ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))",
    "max_entries": 3
  },
  "exit_conditions": [
    {
      "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_below ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))",
      "exit": "all"
    }
  ],
  "slippage": { "pct_of_premium": null }
}
```

It saves with **`W_SLIPPAGE_UNSET`** (spec §9): `pct_of_premium` is `null`, so its results show the slippage percentage as unset rather than zero until the user sets one on the result (SIM-3); for a future, the "premium" is the traded price (the simulator's §5). It also carries **`W_FUTURES_FROM`**: `INDICES_FnO` starts 2026-08-10, so a run starting earlier skips those days as `no_data` for the leg's instrument.

**A day, second by second** (illustrative):

| Second | What happens |
| --- | --- |
| before the session | The 5-minute bars of the current future are built from its seconds' LTPs (BAR-3), aligned to 09:15:00 IST. EMA 21 on 5-minute bars needs 21 closed bars (the spec's §8: seeded with their SMA): the run loads previous trading days for warm-up (read, never traded; the simulator's §3), so on a day with earlier days in the archive both EMAs are already known at the session's start, carried by the previous days' bars, and move with each of today's bars from 09:20:00, when the first one closes. On a run's first day with no earlier day in the archive, they stay unknown until 21 bars have closed. |
| 09:20:00 | The bar 09:15 to 09:20, its frames 09:15:01 to 09:20:00, becomes visible (rule 6). `timing.entry`'s range has not opened (09:45:00), so the crossing it may show is not acted on, and as an event it is gone by the next sample. |
| 10:35:00 | The bar 10:30 to 10:35 is now visible, and on it EMA 9 crosses above EMA 21: the entry's rising edge. A buy is decided at 10:35:00. The stop distance is evaluated now, once: ATR(14) on the visible 5-minute bars is ₹38.20, × 2 = ₹76.40. |
| 10:35:01 | Bought at 10:35:01's ask, say ₹25,061.00; the stop is set at ₹24,984.60 (7,640 paise below the fill). |
| each second after | The future's LTP against the stop. At every 5-minute boundary the exit condition is evaluated on the newly visible bar. |
| 12:10:00 | The bar 12:05 to 12:10 shows EMA 9 crossing below EMA 21: an exit of everything is decided. |
| 12:10:01 | Sold at 12:10:01's bid. One of the day's three entries is used; the leg is flat again, so another rising edge before 14:45:00 may enter again (an entry is evaluated only while its legs are flat: the spec's §1). |
| 15:15:00 / 15:15:01 | If a position is open: exit decided, filled at the next second's touch. |

**The fixture reproduces this table's fills and goes on.** On 2026-10-29: the 09:20:00 cross left alone before the range, the buy decided at 10:35:00 at ₹25,061.00 (ATR ₹38.20, stop ₹24,984.60), the signal exit decided at 12:10:00 at ₹25,005.40, a second rising edge at 13:05:00 bought at ₹25,081.80 and the time exit decided at 15:15:00 at ₹25,086.00, gross −₹3,341.00. On 2026-10-30: a buy decided at 10:45:00 at ₹25,102.80 and its 2 ATR stop decided at 11:07:30, sold at ₹25,022.30, gross −₹5,232.50. With `atr_mult` at 3 that stop holds. The document saves with its two warnings, and the expected fills are worked in exact fractions by `matrix-runs/example_b.py`, apart from the Rust.

A grid sweep of `parameters` makes 3 × 4 = 12 trials (`slow` × `atr_mult`; `fast` declares no sweep values), each a `runs` row of `kind = 'trial'`, each recorded with its daily P&L series (VAL-1), so the deflated Sharpe ratio and the probability of backtest overfitting of the analytics plan count all twelve.

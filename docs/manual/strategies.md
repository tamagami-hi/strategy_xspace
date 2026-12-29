# Writing a strategy: the document

A strategy is one JSON document. The New strategy page writes it for you: its menus fill the fields below, its expression boxes hold the text [expressions.md](expressions.md) describes, and its Parameters section is the `parameters` object of [sweeps.md](sweeps.md). The page's JSON preview shows the document as you build it. This page names everything as the document does, so a validation message's path (`/legs/0/strike`) leads to its place here.

## Units

| What | Written as | Example |
| --- | --- | --- |
| money in the document | whole paise (the page's rupee boxes convert for you) | `4000` is ₹40 |
| money inside an expression | rupees, at most 2 decimal places | `spot > 24987.35` |
| a percentage | a number of percent, at most 7 decimal places | `25` is 25% |
| a ratio (a delta, a multiplier, the ruin level) | a decimal, at most 9 places, not negative | `0.25` |
| a time of day | `"HH:MM:SS"`, IST | `"09:20:00"` |
| a duration | digits, then `s`, `m` or `h` | `"90s"`, `"5m"`, `"2h"` |
| a date | `"YYYY-MM-DD"` | `"2026-08-15"` |

Every key is required, `null` where a value may be absent, except those a document saved before them may leave out: `lazy_legs`, `overall_reentry`, `exit_conditions`, `ruin_level`, `unfilled_entry_cancel_seconds`, `dte_basis`, `one_at_a_time`, `timing.decide_on_bars`, a strike's `min_premium_paise` and `max_deviation_paise`, `books`, a side's `max_entries`, `exit_conditions` and `stop_loss`, `regimes`, `vix.origin`, a leg's `on_stop_loss`, `on_target`, `trailing`, `timed_trailing` and `lock_and_trail`, `trail_to_breakeven`, and the overall `target`, `trailing`, `lock_and_trail`, `daily_limits` and `hybrid_stop_loss`. A key the document does not know is `E_UNKNOWN_FIELD`. A strategy's id, version and owner live beside the document, never in it.

## A whole document

This strategy sells the NIFTY ATM call and put at 09:20, one lot each. Each leg has a stop 25% above its own entry fill. The whole strategy takes its profit at ₹3,000 of MTM, and anything still open leaves at 15:15:

```json
{
  "schema_version": 1,
  "name": "ATM short straddle with stops",
  "description": "Sell the NIFTY ATM call and put at 09:20; a 25% stop on each leg, a ₹3,000 target on the whole, out at 15:15.",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {},
  "timing": { "entry": { "at": "09:20:00" }, "exit_time": "15:15:00", "no_reentry_after": null },
  "filters": { "dte": null, "weekdays": null, "vix": null, "regimes": null, "excluded_dates": null },
  "legs": [
    { "id": "ce_short", "instrument": { "type": "option", "side": "CE" }, "action": "sell", "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": { "stop_loss": { "type": "pct", "value": 25 }, "target": null, "trailing": null,
                "timed_trailing": null, "lock_and_trail": null, "check_on": { "type": "ltp" } },
      "reentry": null, "momentum": null,
      "on_stop_loss": { "open_lazy": [] }, "on_target": { "open_lazy": [] } },
    { "id": "pe_short", "instrument": { "type": "option", "side": "PE" }, "action": "sell", "lots": 1,
      "strike": { "type": "strike_type", "selection": "ATM" },
      "risk": { "stop_loss": { "type": "pct", "value": 25 }, "target": null, "trailing": null,
                "timed_trailing": null, "lock_and_trail": null, "check_on": { "type": "ltp" } },
      "reentry": null, "momentum": null,
      "on_stop_loss": { "open_lazy": [] }, "on_target": { "open_lazy": [] } }
  ],
  "lazy_legs": [],
  "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
  "overall_risk": { "stop_loss": null, "target": { "type": "mtm", "value_paise": 300000 },
                    "trailing": null, "lock_and_trail": null, "daily_limits": null,
                    "hybrid_stop_loss": null, "check_on": { "type": "ltp" } },
  "overall_reentry": null,
  "entry": { "type": "at_time" },
  "exit_conditions": [],
  "slippage": { "pct_of_premium": null }
}
```

- **The entry** is `at_time`, so both legs are entered at `timing.entry`'s 09:20, or at the first captured second within 60 s after it.
- **Each leg's stop** is `pct` of its entry fill. A sold leg's stop sits above its entry, so a call sold at ₹100 stops at ₹125. `square_off` is `"partial"`, so one leg's stop exits that leg alone and the other stays open.
- **The target** is the overall `mtm` target of 300,000 paise, ₹3,000: when the day's realised and open gross P&L reaches it, every open leg exits.
- **The time exit** is `exit_time`: whatever is still open at 15:15 exits then.
- **The slippage percentage** is `null`, so the document saves with the warning `W_SLIPPAGE_UNSET`. You can set it later on the result without running again.

The rest of this page describes each part in turn. More whole strategies are in [expressions.md](expressions.md#worked-examples).

## What happens at each second

For each captured second *t* of the strategy's session, in this order (a second at which a source the legs trade has no frame decides nothing; on a per-second run, nor does a second at which a source the strategy reads last had a frame more than 5 s before: the decisions wait for a fresh frame, and the events say when they were held and for how many seconds, SIM-31):

1. **Fill** the orders decided at earlier seconds, in the order they were decided. Each is priced at the touch `fill_delay_seconds` after its decision (with 0, the decision second's own touch), or under `ltp` at the decision second's LTP (the run settings, below).
2. **Mark** every open position at *t*.
3. **Leg risk**, legs in document order: the stop-loss, the target, then the trailing, lock and breakeven updates. A breach queues that leg's exit.
4. **Overall risk**, in this order: the hybrid stop; the MTM stop with its trailing and lock; the target; the daily limits. A breach queues the exit of every open leg. A leg whose exit is decided but not yet filled stays in the overall MTM at its price until the exit fills (SIM-32). While one open leg has no price on `check_on` the overall MTM is unknown and none of these rules acts; the events say when that began (*Overall risk suspended*, naming the legs) and ended (*Overall risk resumed*). In a strategy held overnight, an exit that found no price all day leaves that hold's MTM unknown to its end: the event then names no leg, and the next hold's rules work again. The daily limits are judged at every second on the day's whole MTM, also in the second the stop fires and while the book is closed out waiting to re-enter: once one is reached the day ends, and neither an entry nor `overall_reentry` opens it again. **Then `exit_conditions`:** one that is true while a leg is open exits every open leg.
5. **Re-entries and lazy legs** triggered at step 3 or 4 of an earlier second whose wait is over.
6. **Entries:** an `at_time` entry at its second, or a waiting entry inside its range when its rule holds. An entry fires only while every leg it opens is flat (a condition entry with sides: every leg of the strategy), so a strategy never adds to a position.
7. **Time exits:** `exit_time`, the session's end, a holding strategy's exit day.

- Every order queued at steps 3 to 7 is decided at *t* and priced at the touch `fill_delay_seconds` later. Even with a delay of 0 it is applied at the next captured second's step 1, so no later step of second *t* sees it filled. Nothing at *t* reads data after *t*.
- The expressions are read once at each second, before step 3, so every step of one second sees the same values.
- A leg has at most one pending order: once its exit is queued it is no longer open, so no leg is exited twice.
- A leg that cannot be resolved (no strike fits its rule, its price is unknown, no lot size) is not entered. The event `unresolved_leg` names why: `no_spot`, `atm_off_axis`, `no_strike`, `strike_not_listed`, `price_unknown`, `lot_size_unknown`, `too_many_lots`, `no_risk_free_rate`, `delta_unknown`, `level_unknown`, or a key code such as `key_out_of_range` when the contract has no key. `on_unresolved_leg` decides the rest.
- Stops and targets compare the leg's `check_on` price with its entry fill exactly; a price at the level breaches it. The exit then fills after the run's fill delay, so it can fill worse than its level.

## The top level

| Field | Values | Notes |
| --- | --- | --- |
| `schema_version` | `1` | |
| `name`, `description` | text | |
| `kind` | `"builder"` | the only kind |
| `underlying` | `{"type":"index","name":"NIFTY"}` or `{"type":"stock","symbol":"M&M"}` | any name the New strategy page's underlying picker lists; an index name is capital letters and digits. `E_UNDERLYING` when the archive holds none of that name. A strategy never names an exchange |
| `session` | `{"start":"09:15:00","end":"15:30:00"}` | the strategy's own window, `[start, end)`: nothing is decided outside it, and a time equal to `end` is outside. Never a parameter |
| `strategy_type` | below | |
| `capital` | `{"source":"run"}` | the capital is entered for each run |
| `selection_price` | `"ltp"` or `"mid"` | the price the premium strike rules read, and the price every leg needs known to resolve. A delta rule reads delta, priced from mids, whatever this says |
| `on_unresolved_leg` | `"skip_day"` or `"skip_leg"` | skip the strategy for the day, or enter the other legs; `skip_leg` with a hedge warns `W_SKIP_LEG_HEDGE` |
| `unfilled_entry_cancel_seconds` | absent, `null`, or whole seconds, at least 1 | when any leg of an entry has not filled that many seconds after the entry was decided (or was left out under `skip_leg`), cancel the whole entry: the waiting legs are withdrawn and the filled ones closed at the next touch ("entry cancelled" on the result's trades, fills and breakdowns, and event `entry_cancelled`; the run's files store these exits as `signal`, which the analyses' exit-reason charts show). The cancelled entry counts toward `max_entries`, and later entries may still open within it. Absent, nothing is cancelled |
| `parameters` | an object | [sweeps.md](sweeps.md) |
| `timing`, `filters` | below | |
| `legs`, `lazy_legs` | lists of legs | ten at most, lazy legs counted |
| `leg_settings` | below | |
| `overall_risk`, `overall_reentry` | an object, or `null` | below |
| `entry` | one of five kinds | below |
| `exit_conditions` | a list of `{"expr":"…","exit":"all"}` | below |
| `slippage` | `{"pct_of_premium": null}` or a percentage ≥ 0 | a sale books that much less, a purchase that much more. It is applied after the run to the stored fills and can be changed on the result without a rerun; `null` saves with `W_SLIPPAGE_UNSET` and is never read as 0 |
| `ruin_level` | absent, `null`, or a fraction of the capital above 0 and at most 1 | the level the risk of ruin is measured against (`0.5` is half the capital). It changes no decision; with none, ruin means equity reaching zero |
| `dte_basis` | absent, `"calendar"` or `"session"` | which DTE the `dte` filter, an expression's `dte` and a positional `entry_dte` and `exit_dte` read, and the result's days and trades show (labelled Session DTE): calendar days to the expiry (absent is the same), or the trading sessions after the day up to it, counted from the holiday table. A Tuesday expiry moved to Monday by a holiday is session DTE 0 on Monday and 1 on Friday. A full Saturday or Sunday session the admin enters beside the holidays, such as a Budget day, counts as a session; a special session such as Muhurat does not. A day whose span reaches a year with no holiday rows reads it unknown (`session_dte_unknown` names the years), so a DTE filter leaves the day out |

**`strategy_type`:**

| `type` | Its other keys | Meaning |
| --- | --- | --- |
| `intraday` | none | squares off at `timing.exit_time`, which is required |
| `btst` | `exit_next_day_at` (a time) | holds overnight and exits at that time on the next trading day; `exit_time` must be `null` |
| `positional` | `entry_dte`, `exit_dte` (whole numbers 0 to 40), `exit_at` (a time) | enters on the day whose DTE is `entry_dte` and exits at `exit_at` on the day whose DTE is `exit_dte`; `entry_dte` below `exit_dte` is `E_DTE` |

DTE counts calendar days to the chain's expiry, 0 on expiry day, unless `dte_basis` is `session`. A calendar DTE that falls on a weekend matches no session: `W_DTE_NO_SESSION` says in how many of the expiries the archive holds it does, each expiry counted from its own date. Under `session`, `entry_dte` and `exit_dte` count trading sessions, so a holiday moves the exit to the session before it, and no warning is given. An option strategy whose hold could reach its expiry warns `W_ONE_EXPIRY`.

A BTST or positional strategy that is flat and has filled nothing in its current hold starts each day afresh: a day it could not enter (it still held at the entry time, a filter set the day aside, its order never filled) does not hold back the next day it may enter. One that entered and was stopped out waits for its exit time before it enters anew.

When the day of an exit holds no price for the contract, the exit waits for one until the close and is then left without a price. The whole hold is then left out of every figure, as if its position had never been taken: the result page names it, with its entry day, its legs and its last known mark, and the Trades tab lists its trades as left out. A day that held nothing else is named "data lost". An entry due that day is missed, and its event names the leg that waited. The next hold starts from a known P&L.

## Timing

| Field | Values | Meaning |
| --- | --- | --- |
| `entry` | `{"at":"09:20:00"}` or `{"between":["09:20:00","15:00:00"]}` | **`at`:** decided at that second, or at the first captured second within 60 s after it (`entry_delayed`), on candles within one frame of the run (a quarter of its bar, or a whole bar where entries are judged only at closes); with none, the day records `entry_missed`. **`between`:** decided at the first captured second in the range at which the entry's rule holds; the end is the last second a first entry may be decided. A waiting entry (a condition, a leg's momentum, overall momentum, a breakout) needs `between` (`E_ENTRY_WINDOW`) |
| `exit_time` | a time, or `null` | intraday: required, every open leg exits at the first captured second at or after it, and no entry or re-entry is decided from then on. A holding strategy: `null` |
| `no_reentry_after` | a time, or `null` | stops re-entries and lazy legs; `null` lets them run to `exit_time` |
| `decide_on_bars` | `"1m"`, `"3m"`, `"5m"`, `"10m"`, `"15m"`, `"30m"`, `"60m"`, a parameter, or `null`; optional | every entry decision waits for a bar of that length to close and reads its close prices (below); absent or `null`, decisions are at the entry second as before |

All three times may be a parameter.

**Deciding entries on bars** (SPEC-42): with `"decide_on_bars": "1m"`, a per-second run builds one-minute bars from its own seconds, on the grid from 09:15, and decides only when one closes.
- **What waits for a close:** the first entry, every re-entry, a lazy leg, a minimum premium's wait, a condition's rising edge, momentum, a breakout and one position at a time's pick. An entry at 09:20:00 is decided at 09:20:00 on the 09:19 bar; one at 09:20:30 waits for 09:21:00.
- **The prices it reads:** each strike's last traded price in the bar, priced only when its volume shows a trade inside the bar. A strike with no trade shown has no price, and neither has any strike on a day recorded without volume. Delta is Black-76 on those closes, never FYERS'. The minimum premium and the richer-premium pick compare the same close prices, so `selection_price` must be `ltp`.
- **What stays per second:** the order fills under the run's fill model and delay from the decision second, and stops, targets, trails, exits and the overall risk are judged every second.
- **On candles:** an `ohlc` or `hybrid` run takes the field only at its own `bar_timeframe` (`E_BAR_TIMEFRAME` otherwise), and then decides entries at candle closes only.
- **In the builder:** Timing, *Decide entries on bars*: *None* (the default) or a bar length. An entry time or a range's end at or after `exit_time`, a range whose start is not before its end, or a time outside the session is `E_TIME_ORDER`.

## Filters

Each key is required, `null` when it is not used.

| Filter | Values | Keeps a day when |
| --- | --- | --- |
| `dte` | a list of DTEs 0 to 40, or `null` | its DTE, in calendar days or under `dte_basis` `session` in trading sessions, is listed |
| `weekdays` | `"mon"` to `"sun"`, or `null` | its weekday is listed |
| `vix` | `{"op":"above"|"below","value_x100":1500,"at":"entry"|"day_open","origin":null}`, or `null` | India VIX × 100 at the day's first entry second (`entry`) or the session's first captured second (`day_open`) is above or below the value. Equal, or VIX unknown, is not kept. `origin` names another index's chain file to read VIX from on a day without NIFTY's; on candles any `origin` reads India VIX's own minute file, for an index and a stock strategy alike (Q219) |
| `regimes` | `{"vix_bucket":["low","mid"]}`; regimes `vix_bucket` and `realised_vol_tercile` (labels `low`, `mid`, `high`) and `trend` (`up`, `down`, `flat`); or `null` | its label, worked out at the day's first entry decision, is listed. `vix_bucket` places India VIX at that second among the terciles of earlier closes; `realised_vol_tercile` places the previous session's realised variance among its earlier terciles; `trend` compares the previous close with the mean of the last 20 closes. A label needs 20 earlier sessions; a day without one is not kept. The labels come from the archive's daily table of index days, so a stock strategy's run with a regime filter is refused (`E_SERIES_FOR_MODE`), as every run on candles is |
| `excluded_dates` | a list of dates, or `null` | it is not listed |

- **For an intraday strategy the filters are applied after the run:** the run trades every day, and the filters become the result's base view, which you change on the result without rerunning. Each change there is a trial ([sweeps.md](sweeps.md)). A BTST or positional strategy runs its filters inside the test.
- Filters are never parameters. To compare filter settings, adjust the result.
- A removed day is `filtered`, counted under the filter's name, and counts as a flat day in every ratio.
- A `dte` filter on a strategy whose every leg is equity warns `W_DTE_NO_EXPIRY`; a run is refused until its caller accepts the warning, and then goes without the filter.

## Legs

| Field | Values |
| --- | --- |
| `id` | text, unique across `legs` and `lazy_legs`: what `leg("id")`, `open_lazy` and a breakout's `open` name |
| `instrument` | `{"type":"option","side":"CE"|"PE"}`, `{"type":"future","slot":"current"|"mid"|"far"}` or `{"type":"equity"}` |
| `action` | `"buy"` or `"sell"` |
| `lots` | a whole number from 1; the quantity is lots × the admin's lot size for the contract |
| `strike` | a strike rule for an option leg; `null` for a future or an equity |
| `risk` | below |
| `reentry`, `momentum` | `null`, or below |
| `on_stop_loss`, `on_target` | `{"open_lazy":["id", …]}`: the lazy legs the event opens |

A stock's options are traded only on candles, from its candle chain: the archive holds none, so a per-second run of a stock option leg answers `E_STOCK_OPTION`; an index has no equity leg (`E_TYPE`), and a strike rule on a future or an equity is `E_STRIKE_FOR_NON_OPTION`. Every index future leg warns `W_FUTURES_FROM` at save, whatever the dates: the archive's index futures start on 2026-08-10, so earlier days have none.

### Strike rules

| `type` | Fields | Resolves to |
| --- | --- | --- |
| `strike_type` | `selection`: `"ATM"`, `"ITM1"` to `"ITM20"`, `"OTM1"` to `"OTM20"` | ATM is the listed strike nearest the spot (a tie takes the lower); when the spot lies beyond the outermost listed strike by more than half the gap between the two outermost strikes on that side, no strike is ATM and the leg is not entered (`atm_off_axis`, SPEC-29); ITM*n* and OTM*n* are *n* listed strikes away on the frame's own axis, ITM below ATM for a CE and above it for a PE |
| `premium_range` | `lower_paise`, `upper_paise` | among strikes priced inside the range, the one nearest ATM, a tie the one further out of the money |
| `closest_premium` | `target_paise`; `max_deviation_paise`, optional | the strike priced nearest the target; a tie takes the one nearer ATM, then the one further out of the money. With `max_deviation_paise`, a nearest price further than that from the target leaves the leg unresolved; without it, any distance is taken |
| `premium_gte` | `threshold_paise` | the farthest-OTM strike priced at or above the threshold |
| `premium_lte` | `threshold_paise` | the nearest-ATM strike priced at or below the threshold, a tie the one further out of the money |
| `straddle_width` | `multiplier` (a ratio), `direction`: `"up"` or `"down"` | ATM ± multiplier × (ATM CE + ATM PE), at the nearest listed strike |
| `closest_delta` | `target` (at most 1; a PE's delta is compared as its absolute value) | the strike whose delta is nearest the target |
| `delta_range` | `lower`, `upper` | among strikes whose absolute delta lies in the range, the one nearest its middle |
| `exact_strike` | `strike_paise` | that strike, if the day's chain lists it |
| `chain_pick` | `mode`: `"offset"` with `steps` (signed, counted up the axis), or `"exact"` with `strike_paise`; `picked_on`: `"YYYY-MM-DDTHH:MM:SS"` | a strike clicked on the option chain panel |

Every rule reads the frame's own strike axis at *t*, inside ATM ± 50 listed strikes, at `selection_price`. A strike whose price or delta is unknown is left out; a rule that finds nothing leaves the leg unresolved.

**A minimum premium** (SPEC-39): every rule takes an optional `min_premium_paise`, a whole number of paise from 1 or a `{"param"}`, beside its own fields, for example `{"type":"closest_delta","target":0.3,"min_premium_paise":3000}`. Absent or `null` it is None, and the rule works as it did before the field existed. With it, the rule chooses its strike as always and then reads that strike's price at `selection_price`: priced under the minimum, the leg is not opened then and waits; priced at it or above, it opens. A waiting leg is neither `skip_day` nor `skip_leg`, whatever `on_unresolved_leg` says, and the other legs enter as usual. It is tried again at each later decision, by its own rule, until its strike qualifies, and it then opens alone with the reason `entry`; `no_reentry_after`, or the exit when that is unset, ends the wait, and a wait that ends so without opening records one `floor_wait_ended`. A re-entry under its minimum waits the same way and counts against `max_count` only when it opens. While a leg with a minimum waits, a moment its rule cannot price at all (no spot, no price, no delta, no repo rate) is passed over and the wait goes on (SPEC-41); only a contract with no key, no lot size or a strike not listed for the day ends it. A re-entry at cost reopens the same contract, so the minimum does not apply to it. A condition whose legs all wait counts its entry only when one of them opens. A leg never opens a second position while one is open or pending. The day's events hold one `under_min_premium` (`{"strike_paise","price_paise","min_premium_paise"}`) when a wait starts. A breakout's `{"leg"}` source follows its leg's rule without the minimum, since it is watched, not traded. A minimum above every price its rule can choose (a `premium_lte` threshold, a `premium_range`'s upper end, or a `closest_premium` target plus its `max_deviation_paise`, under it) is `E_TYPE` at `/legs/N/strike/min_premium_paise`.

- **In the builder:** every option leg shows *Minimum premium*, *None* (the default) or *₹*; *₹* adds *Minimum premium, ₹*, which takes rupees or a parameter and is saved in paise. *None* writes no `min_premium_paise` at all, so a strategy saved without one still reads in the previous release.

**A hedge** is a bought leg of `legs` that opens in the same entry as a sold leg (with sides, a bought leg of a side that also sells). A hedge chosen by a premium rule (`premium_range`, `closest_premium`, `premium_gte`, `premium_lte`) is always strictly further out of the money than ATM, above it for a CE and below it for a PE, so a wing never lands on the ATM strike. `skip_leg` on a strategy with a hedge warns `W_SKIP_LEG_HEDGE`, since a hedge left unresolved would leave its sold legs open alone; `skip_day` or `unfilled_entry_cancel_seconds` keeps the entry together.

### Leg risk

| Key | Values | Meaning |
| --- | --- | --- |
| `stop_loss`, `target` | `{"type":"pct","value":25}`, `{"type":"points","value_paise":4000}`, `{"type":"premium","level_paise":15000}`, `{"type":"expr_at_entry","expr":"…","as":"points"}`, `{"type":"underlying","value_paise":5000}`, `{"type":"delta","value":0.5}`, or `null` | `pct` of the entry fill; `points` a distance per unit (a `pct`, `points` or `underlying` stop or target is above 0, since at 0 it would exit at the entry); `premium` an absolute price; `expr_at_entry` a distance in paise worked out once, at the entry decision, from an expression ([expressions.md](expressions.md)); `underlying` a move of the underlying from its price at the leg's entry fill, against the leg for a stop (a sold call or a bought put when it rises that far, a bought call or a sold put when it falls) and with it for a target, a stock's underlying being its own cash price and an index's its own spot, for a future or an equity leg too, kept from the entry for a leg held overnight, and where that price is not known the level is not judged and the day's events say `spot_unknown` (an index strategy with an option leg writes no such event), and where that level is reached while the leg itself has no price, the leg closes at its next price and the day's events say `exit_awaits_price`; `delta` the leg's delta, from above 0 to 1, a sold leg stopping when it grows to it and a bought leg when it shrinks to it, on an option leg only. For a sold leg the stop sits above the entry and the target below; for a bought leg the reverse |
| `trailing` | `{"x":{"type":"pct","value":10},"y":{"type":"pct","value":5}}`, each `pct` (of the entry fill) or `points` (`value_paise`), or `underlying` (`value_paise`) beside an `underlying` stop | with *m* the best favourable move so far (of the underlying, beside an `underlying` stop, while the leg itself has no price too), the stop moves ⌊*m* / X⌋ × Y in your favour, and never back. Needs a `stop_loss`, and each step is in its stop's own unit; a `delta` stop takes no `trailing` and no `lock_and_trail` |
| `timed_trailing` | `{"start_after":"30m"}` | the trailing and the lock start counting only that long after entry; needs a trailing or a lock |
| `lock_and_trail` | `{"lock_at_paise","lock_profit_paise","trail_every_paise","trail_by_paise"}`, per unit | when the profit reaches `lock_at`, the stop locks `lock_profit` (not above `lock_at`); then every further `trail_every` moves it `trail_by` |
| `check_on` | `{"type":"ltp"}`, `{"type":"touch"}` or `{"type":"candle_close","timeframe":"1m"}` | the price a breach is judged on: the LTP; the touch the exit would trade at (the ask for a sold leg, the bid for a bought one); or the close of a derived bar (`1m` `3m` `5m` `10m` `15m` `30m` `60m` `1d`), decided when the bar ends |

Each new entry fill resets the leg's stop. A stop moved this second counts from the next, and an exit on a moved stop has the reason `trail` and counts as the leg's stop for its re-entry and for breakeven.

- **In the builder:** each leg's *Stop-loss* and *Target* offer *underlying points* and, on an option leg, *delta* beside the premium levels. Beside an underlying stop, *Protect profit*'s steps are in underlying points; beside a delta stop there is no *Protect profit*, and choosing one clears the steps, the lock and the delay. A version holding something the form cannot show opens as its JSON, and its owner's *Edit as JSON* writes the next version by hand, with *Validate* and *Save as version N*.

**`leg_settings`:** `square_off` is `"partial"` (a leg's stop or target exits that leg only) or `"complete"` (it exits every leg and ends the day's entries and re-entries). `trail_to_breakeven` is `null`, `{"mode":"all_legs"}` or `{"mode":"sl_legs_only"}`: when one leg's stop is hit, the other open legs' stops move to their entry fills (only legs with a stop in force under `sl_legs_only`), never loosening a tighter stop.

### Re-entry, momentum and lazy legs

**Re-entry** after the leg's stop or target: `{"on":"stop_loss"|"target"|"both","type":"…","max_count":2}`, never after `no_reentry_after`.

| `type` | Waits for | Then |
| --- | --- | --- |
| `re_asap` | nothing | resolves the strike again and enters at the next second |
| `re_asap_reverse` | nothing | the same with the opposite action |
| `re_cost` | the same contract's price to come back to the leg's first fill of the day (at or below it for a sold leg, at or above for a bought one) | re-enters that contract |
| `re_cost_reverse` | the same | enters that contract with the opposite action |
| `re_momentum` | the leg's `momentum`, measured afresh from the first flat second | resolves the strike again and enters; without a `momentum` it acts as `re_asap` |
| `re_momentum_reverse` | the same | with the opposite action |

**Momentum** on a leg: `{"type":"pct_up"|"pct_down"|"points_up"|"points_down","value":…}`, points in paise from 1. At the start of `timing.entry`'s range the strike is resolved and its price noted; the leg enters when its price has moved that much, before the range ends. It needs `between`, and it cannot sit beside a condition, overall-momentum or breakout entry (`E_ENTRY_KIND`).

**Lazy legs** have the shape of `legs` and are not entered at the start. A leg's `on_stop_loss.open_lazy` or `on_target.open_lazy` opens them at the next captured second; one with a `momentum` then waits for it, and one already open is left as it is.

### One position at a time

`"one_at_a_time": {"pick":"highest_premium","max_entries":10}` at the top level holds one position in total across the legs (SPEC-40); absent or `null`, nothing changes. While any leg holds a position or a pending order, no leg opens. From the entry time, whenever the strategy is flat (at its entry, and after each leg's stop or target), every leg is chosen by its own strike rule and minimum premium, and the one priced highest at `selection_price` opens, a tie going to the first listed; the first open is an `entry`, the later ones `re_entry`. With none qualifying it checks again at each later decision until `no_reentry_after`, or the exit. `max_entries` (from 1, or a parameter) caps the day's opens across all legs. A time exit, an overall exit, a daily limit or a complete square-off opens nothing more. Each open records `one_at_a_time_pick`, naming every leg's strike and price, or why it could not be chosen. A leg's `reentry` or `momentum`, a lazy leg, an entry other than `at_time`, or an `overall_reentry` beside it is `E_TYPE`. With a `between` entry the first open must come inside the range, else the day records `entry_missed`.

- **In the builder:** under an *Immediate at the entry time* entry, tick *One position at a time*, then *When flat, open* (*the richest premium*) and *Max entries*. While it is on, each leg's *Re-entry*, its lazy-leg links and *Add a lazy leg* are disabled, with a line saying why.

## Overall risk and overall re-entry

`overall_risk` judges the strategy's MTM: the day's realised and unrealised gross P&L of every leg (since entry for a holding strategy), on the `check_on` prices, unknown when any position's price is. Nothing fires until a leg has filled.

| Key | Values | Exits every leg when |
| --- | --- | --- |
| `stop_loss` | `{"type":"mtm","value_paise":-500000}` or `{"type":"premium_pct","value":50}`, or `null` | the MTM is at or below the value (write a loss as a negative number), or has lost that percentage of the combined premium at entry, \|sold − bought\| × quantity of each leg's first fill |
| `target` | `{"type":"mtm","value_paise":300000}` (above 0) or `{"type":"premium_pct","value":60}` | the MTM is at or above it |
| `trailing` | `{"x_paise":100000,"y_paise":50000}` | the leg trailing's whole steps, on the MTM; needs a `stop_loss` |
| `lock_and_trail` | the four paise amounts of a leg's lock, on the MTM | as for a leg |
| `daily_limits` | `{"max_loss_paise":800000,"max_profit_paise":null}`, each positive or `null` | the day's MTM reaches the loss or the profit: it exits and blocks entries for the day |
| `hybrid_stop_loss` | `{"mode":"protect_profit"|"cut_loss","activation_decay_percent","base_sl","hard_sl","scaling_factor","trail_down_with_profit","trail_distance_paise"}` | the open legs' combined premium reaches the stop in force: below |
| `check_on` | as for a leg | |

**The hybrid stop** watches the open legs' combined premium, \|sold − bought\| × quantity, in paise, and exits every leg when that premium is at or above the stop in force:

- **`protect_profit`** holds `base_sl` until the premium has fallen `activation_decay_percent` from its value at entry, then `hard_sl` from that second on.
- **`cut_loss`** holds `hard_sl` from the start. While the premium stands at least `activation_decay_percent` above its value at entry, a second stop of `base_sl` − (rise − activation) × `scaling_factor` applies too, the rise and the activation in percentage points and `scaling_factor` in paise of premium per point.
- **Trailing is optional in either mode:** with `trail_down_with_profit: true`, a further stop stands `trail_distance_paise` above the lowest premium seen.
- Nothing has a built-in value: `cut_loss` without `scaling_factor`, or trailing without `trail_distance_paise`, is `E_TYPE` at the missing key.

After an overall exit no leg re-entry and no lazy leg fires that day. **`overall_reentry`** (`{"on","type","max_count"}`, a leg re-entry's types) re-enters the whole strategy after an overall stop or target; it needs an `overall_risk`. A daily limit and a `complete` square-off are not re-entered. After a re-entry the overall stop, target, trailing and lock start again: they measure the MTM from the realised P&L at the re-entry, and `premium_pct` reads the new first fills. The daily limits keep reading the whole day's MTM.

## The entry

`entry` is exactly one of these:

| `type` | Other keys | Enters |
| --- | --- | --- |
| `at_time` | none | every leg at `timing.entry`, or as its own `momentum` allows |
| `condition` | `expr` (an expression, [expressions.md](expressions.md)), `max_entries` (a whole number from 1) | every leg on the expression's **rising edge** inside `between`, at most `max_entries` times a day |
| `condition_sides` | `max_entries`, `books` (`"shared"`, the default, or `"per_side"`), `sides`: a list of `{"expr":"…","open":["id", …]}`, and with `per_side` each side's own `max_entries` and `exit_conditions` | one side's legs on that side's rising edge: below |
| `overall_momentum` | `on`: `"combined_premium"`, `move`: `"points_up"` or `"points_down"`, `value_paise` | every leg when the legs' combined premium has moved that much from its value at the range's start |
| `range_breakout` | below | the legs named for the side that breaks |

**A condition's rising edge.** The entry fires when the expression becomes true after a second at which it was not, unknown counting as not true. A level that stays true does not enter again after an exit: it must fall and rise again. The expression is read from the day's first second and the range only says when an edge may enter, so a level already true before the range enters only after it has fallen and risen again, and an edge that comes while a leg is open is spent. An entry counts toward `max_entries` when it fires and opens at least one leg: one whose legs all fail to resolve under `skip_leg` opens nothing and is not counted, so the next rise tries again. A counted entry clears a re-entry still waiting on a leg it opens, so that re-entry never opens the leg a second time.

### One strategy, two sides

**`condition_sides`.** Buying the ATM call when the spot's fast average crosses above its slow one, and the ATM put when it crosses below, is one strategy with a side for each:

```json
"legs": [ { "id": "ce_long", … }, { "id": "pe_long", … } ],
"entry": { "type": "condition_sides", "max_entries": 2, "sides": [
  { "expr": "ema(bar(spot, \"5m\").close, 9) crosses_above ema(bar(spot, \"5m\").close, 21)", "open": ["ce_long"] },
  { "expr": "ema(bar(spot, \"5m\").close, 9) crosses_below ema(bar(spot, \"5m\").close, 21)", "open": ["pe_long"] } ] }
```

Here `ce_long` buys the ATM CE and `pe_long` the ATM PE, one lot each, each with a 30% stop, entered between 09:30 and 14:30 and out at 15:15.

- Each side's expression enters on its own rising edge, as a condition's does, and opens only its own legs, resolved at that second.
- A side enters only while every leg of the strategy, lazy legs included, is flat, and while no leg outside it waits to re-enter or to open. An edge that comes at any other moment is spent. So in the example a cross below while the call is still open opens no put.
- When two sides rise in the same second the first listed that may enter does; a side held by a waiting leg of another side gives way to the next.
- `max_entries` counts the entries of every side together: with 2, a call stopped out may be followed by a put the same day.
- Every leg of `legs` belongs to exactly one side: a leg no side opens is `E_LEG_NO_SIDE`, a leg named twice `E_LEG_TWO_SIDES`, and a lazy leg in `open` is `E_LEG_ID` (it still opens on another leg's stop or target). A leg's momentum beside it is `E_ENTRY_KIND`, and it needs `between`.
- With one shared book (`books` left out, or `"shared"`), stops, targets, re-entries, overall risk and exit conditions act on whichever legs are open. An `overall_reentry` re-enters the side that entered last.

### Each side its own book

**`books: "per_side"`.** The spike put and the call that follows it are one strategy whose sides keep their own books, so it trades as the two separate strategies would:

```json
"entry": { "type": "condition_sides", "max_entries": 2, "books": "per_side", "sides": [
  { "expr": "<put entry>", "open": ["pe_short", "pe_hedge"], "max_entries": 1,
    "exit_conditions": [{ "expr": "<straddle ladder crossing>", "exit": "all" }] },
  { "expr": "<call entry>", "open": ["ce_short", "ce_hedge"], "max_entries": 1,
    "stop_loss": { "type": "premium_pct", "value": 75 } } ] },
"overall_risk": { "stop_loss": { "type": "premium_pct", "value": 50 }, … },
"exit_conditions": []
```

- Each side's entry starts its own overall cycle: the overall stop, target, trail, lock and hybrid stop judge only that side's legs from its entry, and a `premium_pct` reads that side's first fills. So the call's 50% is 50% of the call's premium, and the put's loss is not in it. `daily_limits` still read the whole day, at every second: once one is reached the day ends and no side enters.
- An overall stop or target ends only that side's book: its legs are squared off and that side does not enter again that day, but another side may enter on its own edge while `max_entries` allows. A daily limit, a `complete` square-off or `skip_day` still ends the day.
- A side may enter in the very second another side's legs are queued to close, by an exit condition, a leg's stop or target, or an overall exit, so the call can take over from the put without losing a second; both fill at the next touch. Its own legs must be flat: an edge that comes while they close is spent.
- A side's `max_entries` caps that side alone; the strategy's `max_entries` still counts every side. A side's `exit_conditions` act only while that side's legs are open and close only them; the strategy's `exit_conditions` close every open leg.
- A side may carry its own `stop_loss`, written as `overall_risk.stop_loss` is. It takes the overall stop's place for that side's book only, judged on that side's own premium and MTM and ending only its book: above, the put stops at 50% of its premium and the call at 75% of its own. A side without one keeps the overall stop. The overall trail and lock move from the side's stop; the target, the hybrid stop, the daily limits and how the MTM is checked stay the strategy's.
- A side's `max_entries`, `exit_conditions` or `stop_loss` under a shared book is `E_PER_SIDE_ONLY`, and so is a side's `stop_loss` when the entry has one side. A side's `stop_loss` needs an `overall_risk` (`E_TYPE`).
- **In the builder:** under the entry choose *Sides, each its own expression*, then *Each side its own book*. Each side then shows *Side N entries a day, at most*, *Side N stop-loss in* (*the overall stop*, *₹ of its own MTM* or *% of its own combined premium*) and its own exit conditions. Switched back to *One shared book*, a side's cap, stop and exits stay in the form but are not saved, and a note names the sides that hold them.
- **On the replay:** the chart **Strategy MTM** draws each book's base and stop from its own entry, a side's own stop where it has one, and a side's own exit lines are in force only while that side's legs are open.

**`range_breakout`:**

| Key | Values |
| --- | --- |
| `kind`, `range_days` | `"intraday"`, `"btst"` (the range is the previous day's) or `"positional"`. `range_days` is required for `positional` and `E_TYPE` on the other two |
| `source` | `"spot"`, `{"future":"current"|"mid"|"far"}`, or, for `kind: "intraday"` only, `{"leg":"id"}` (that leg's contract, resolved at `range_start`; `E_TYPE` on a `btst` or `positional` range). A contract, an option, a future or a stock, has no price until it first trades that day (SPEC-30, SPEC-33): the range leaves out the previous close it shows before then |
| `range_start`, `range_end` | times inside the session: the range is the source's high and low over `[range_start, range_end)`, known at the first captured second at or after `range_end`. On an intraday range, `timing.entry`'s range must start at or after `range_end` (`E_TIME_ORDER`) |
| `breakout` | `"high"`, `"low"` or `"either"`: which side counts |
| `buffer` | `{"type":"points","value_paise":500}` or `{"type":"pct","value":0.1}`, beyond the range's end |
| `on_high`, `on_low` | `{"open":["id", …]}`: the legs each side opens; a side that counts must open one |
| `stop_loss_at_range` | `null` or `"opposite_end"`: each opened leg exits when the source crosses the range's other end |
| `check_on` | `ltp` or `candle_close` (`touch` is `E_TYPE`) |

A day has one breakout. A BTST or positional range is drawn on the run's own earlier days, so on a run's first day it is unknown and does not trade.

**`exit_conditions`:** each `{"expr":"…","exit":"all"}`. One true at any second while a leg is open exits every open leg (fill reason `signal`, event `exit_condition`). It is a level, with no edge, and `"all"` is the only scope: an exit condition cannot close one leg.

## What the replay draws

A replay of a day with the strategy attached draws what the engine holds at each second, never ahead of it. Each position the strategy opens is a box on its instrument's chart, long or short as the leg buys or sells: its entry, its stop zone and its target zone, each edge stepping at the second the engine moved it (a trail, a lock, breakeven), closing at the exit with its reason, and its R:R from the entry, or "no risk left", "no target" or "no stop" in words. The overall risk is the book's box on the chart **Strategy MTM**, the gross MTM the overall rules judge, in rupees: the cycle's base, the overall stop and target and their trail, the hybrid stops on the MTM, and the daily limits as lines. The P&L fills that box as it moves, green from the base up while in profit and red from the base down while in loss, darker than the zones around it: the lighter green is the best so far, or the way to the target, and the lighter red the way to the stop. A strategy with no overall risk has the same box measured from zero, with no stop or target. With `per_side` books the box is the open side's own cycle, drawn on the day's MTM where that side's MTM is zero, and the chart's **Book** select shows the whole day or one side's own book: that side's MTM from 0 at each of its entries to its exit, with its overall stop, target, their trail and its hybrid stops, and without the daily limits or the conditions' lines, which read the whole day (a strategy with one shared book, or with no overall risk, has no Book select); a side's own exit lines are named by its side ("Side 1 exit") and count only while its legs are open, and an edge a side meets after its book was ended is marked spent, "book ended". Re-entry levels, momentum's noted price and trigger, a breakout's range and triggers and a range stop are stepped lines. The **Strategy** menu on each chart turns the boxes and these levels on and off; the condition lines ([expressions](expressions.md#on-the-replays-charts)) are each ticked in the chart's **Indicators** menu, under Strategy lines. A run stores none of this: a day opened from a run's Days tab is drawn by the replay's own one-day run, which starts the day flat, so a BTST or positional day may differ from the run's.

## Run settings

These belong to each run, not to the document. Run setup, sweep setup, the hold-out form and the replay ask for them:

| Setting | Values |
| --- | --- |
| `data_mode` | `per_second`, or `ohlc`, a run on FYERS' candles ([expressions](expressions.md#in-an-ohlc-run)) with `bar_timeframe` `1m`, `3m`, `5m`, `10m`, `15m`, `30m` or `60m`, `fill_model` `next_bar_open` and `candles` (`path`, `slippage_paise`, `iv`, `delta`: `black76`, Black-76 on each strike's close and the default, or `fyers`, FYERS' own with ours in its gaps, which a run stored without it reads as, SRC-20, and `entry_iv`: whose at-the-money IV is written down beside each entry, `own`, ours at the moment of the entry and the default, or `fyers`, FYERS' own of the last closed minute; no trade changes with it, ENG-57). A run, a sweep, a walk-forward and a hold-out's spend all take `ohlc`, and a BTST or positional strategy holds across candle days. A day the 1-minute candles hold is built from them, flagged derived, and partial where a minute is missing, and only a day without them is read from the timeframe's own folder (BAR-8), and the last bar is short where the close cuts it; `1d` is refused, and so are `spike()` and a VWAP at any timeframe but `1m`. A stock strategy on candles trades its future, equity and option legs from the minute files that hold them, at every timeframe, its bars built from its minutes as an index's are, its spot's `vwap()` and a bar's `.volume` read its equity's minute volume, with an option leg too (Q218), and it reads India VIX from VIX's own minute file, with an option leg or without, unknown on a day without it (Q187, Q219). `hybrid` (ENG-12) walks one range in date order: each day the archive holds runs per second by the run's own `fill_model`, each other day on its candles at the run's `bar_timeframe`, filled at the next bar's open with `candles`' slippage, positions carry across a change of source, and each day of the result names its source; it takes an index strategy whose legs are all options, and a stock strategy's future and equity legs (its days the archive's `STOCKS` files and its own minute files, its option legs `E_STOCK_OPTION` since the archive holds none), in a run, a sweep, a walk-forward or a hold-out's spend (each trial the hybrid run of its own values, a walk-forward's windows cut from the days either source holds, the spend charged to the hold-out once, Q201). `candles.prefer` (`seconds` or `minutes`, Q199) names the type that wins a day both sources hold; the other runs the days it lacks, each such day with a `source_fallback` event saying why. An expression that remembers earlier samples (an indicator, a cross, a lag, a lookback, a VWAP, a spike, a bar) carries nothing across a change of source: on the first day of the new source it starts again and warms up as at a run's start, counting that source's own samples, and the day carries the event `warm_up_restarted` (Q200). Run setup asks the data first, Seconds, Minutes or Both, and then shows only that type's fields: Seconds the archive's days, the untrusted days, the fill model and the delay; Minutes the candles' days, the timeframe, the candle path, the slippage, the IV form, the delta and the IV kept at each entry (ours first and chosen in both), and no fill model or delay. For an index or a stock whose range both sources hold, Seconds can also run the days only the candles hold and Minutes the days only the archive holds, each when you tick it; the run is then sent as `hybrid` with the chosen type first, and the other type's fields appear under a heading naming the days they apply to. Left unticked, Seconds is a `per_second` run and Minutes an `ohlc` run. Both is a `per_second` and an `ohlc` run, each on its own data, each with its own heading. `ssp-app check run --hybrid [--minutes-first]` runs one. Sweep setup offers Seconds or Minutes, each where the range holds that data and sent as run setup sends them (Q198), and the hold-out form Seconds or Minutes over the hold-out's dates, sent the same way |
| `fill_model` | `next_touch` (a buy at the ask, a sell at the bid), `same_touch`, `ltp` (the decision second's LTP, ignoring the spread); `next_bar_open`, an `ohlc` run's only model, is refused in a `per_second` run. On candles every fill moves `slippage_paise` against the trader, and an option's sale, index or stock, never fills below its contract's tick (SIM-23, SIM-27): Dhan's tick for the contract that day, or before Dhan's files NSE's rule (5 paise, or 1 paisa for an NSE stock option below an underlying of ₹250, by the stock's last price before the sale, from its equity candles, else its future's), flagged as NSE's rule, or, with no price of the stock known at all, 1 paisa, flagged "tick unknown: floored at 1 paisa"; a future or equity sale has no floor |
| `fill_delay_seconds` | the whole seconds after the decision at whose touch every order fills: 1 is `next_touch`'s default, 0 is the decision second's touch and is labelled optimistic; `ltp` takes only 0 |
| `capital_paise` | the capital ratios are worked out on; `null` gives rupee metrics only |
| `brokerage_plan_id` | an admin plan, or `null`: net P&L is then labelled "excl. brokerage" |
| `benchmark_sharpe` | the annual Sharpe ratio `psr_benchmark` measures against, or `null` |
| `include_untrusted_days` | `false` by default; `true` also runs over the earliest index days, 2026-07-23 to 2026-08-31, recorded in an older format whose strike axis may be wrong |

A second missing for the instrument fills at the next captured second. An option entry waits for OI above 0. An exit whose delay runs past the close fills at the last touch it saw (`filled_before_its_delay`), or its decision second's touch, else it is `unfilled_at_close`: the data holds no later price of the contract that day, so the exit is priced and charged at the last one, and the result names the day, when the price is from and what the day adds. The slippage each fill met is measured and shown beside the slippage percentage.

## Validation codes

Every save and every run returns all its problems at once, each `{"code","path","message"}`. Warnings (`W_…`) save; errors (`E_…`) do not. The expression codes are explained in [expressions.md](expressions.md), the parameter and sweep codes in [sweeps.md](sweeps.md).

| Code | Means |
| --- | --- |
| `E_SCHEMA_VERSION` | `schema_version` is not 1 |
| `E_UNKNOWN_FIELD` | a key this document does not have |
| `E_TYPE` | a value of the wrong type or shape: a trailing with no stop, a lock's profit above its trigger, a delta above 1, an overall `mtm` target not above 0, `overall_reentry` with no `overall_risk`, a breakout side that counts and opens no leg, and the like |
| `E_SESSION` | the session's start is not before its end |
| `E_TIME_ORDER` | times out of order or outside the session; `exit_time` missing on an intraday strategy or set on a holding one |
| `E_ENTRY_WINDOW` | a waiting entry with `at` instead of `between` |
| `E_ENTRY_KIND` | a leg's momentum beside a condition (with sides or without), overall-momentum or breakout entry |
| `E_NO_LEGS`, `E_TOO_MANY_LEGS`, `E_LEG_ID` | no legs; more than ten with lazy legs; an empty, repeated or unknown leg id, or a lazy leg in a side's `open` |
| `E_LEG_NO_SIDE`, `E_LEG_TWO_SIDES` | `condition_sides`: a leg no side opens, at `/legs/<n>`; a leg named a second time, at that name |
| `E_PER_SIDE_ONLY` | `condition_sides`: a side's own `max_entries`, `exit_conditions` or `stop_loss` without `"books": "per_side"`, or a side's `stop_loss` on an entry with one side, at that key |
| `E_STRIKE_FOR_NON_OPTION`, `E_STOCK_OPTION` | a strike rule on a future or equity leg; an option leg on a stock in a per-second or hybrid run; an expression of a stock strategy with no option leg that reads an option chain (`option(…)`, `straddle(…)`, `straddle_vwap(…)`, `atm_iv`, `iv(…)`, `delta(…)`, `oi_change(…)` of an option, `pcr(…)`, `iv_rank(…)`), at that expression, when the strategy is checked, saved or run |
| `E_UNDERLYING` | the catalogue lists no underlying of that kind and name |
| `W_NOT_BACKTESTABLE` | an instrument the legs trade cannot be backtested (no lot size, no charge rate, unclassified…); a run is refused with `422 not_backtestable` |
| `E_PARAM_UNKNOWN`, `E_PARAM_TYPE`, `E_SWEEP` | a parameter naming nothing; a value that does not fit its use; a sweep that cannot be expanded |
| `E_EXPR_PARSE`, `E_EXPR_TYPE`, `E_INDICATOR_INPUT` | an expression that does not parse, does not type-check, or gives an indicator a wrong input |
| `E_SERIES_FOR_MODE`, `E_BAR_TIMEFRAME` | at run creation: a series the data mode lacks; a regime filter on candles, or on a stock strategy in any mode; a `bar_timeframe` missing or given for the wrong mode, or a `timing.decide_on_bars` other than an `ohlc` or `hybrid` run's `bar_timeframe` |
| `E_DTE` | a DTE outside 0 to 40, or `entry_dte` below `exit_dte` |
| `E_FILTER` | a VIX filter with a negative value or an unknown `op`, `at` or `origin`; an unknown regime or label; a weekday or date that is not one |
| `E_SLIPPAGE`, `W_SLIPPAGE_UNSET` | a negative slippage percentage; no percentage set |
| `W_DTE_NO_EXPIRY` | a `dte` filter on an equity-only strategy |
| `W_SKIP_LEG_HEDGE` | `on_unresolved_leg` is `skip_leg` on a strategy with a hedge, which could open its sold legs without their wing |
| `W_FUTURES_FROM`, `W_ONE_EXPIRY`, `W_DTE_NO_SESSION` | any index future leg, at every save whatever the run's dates, since the archive's index futures start on 2026-08-10; an option hold that could reach its expiry; a positional calendar DTE that falls on a weekend before some expiry the archive holds |

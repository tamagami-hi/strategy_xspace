# The strategy builder's document: a plan

**Status: planned 2026-10-29 from the operator's decisions ENG-1, ENG-2, SPEC-1 to SPEC-4, SIM-3 and ANA-6 ([decisions.md](../decisions.md)); revised the same day for the second round (the builder is the only way to write a strategy; entry at a time or within a range; an intraday strategy's filters and its slippage percentage applied after the run). The field names, the evaluation order and the expression language are the planning agent's build choices. Nothing is built.** The document is what the dashboard's builder edits, what the `spec` module of `ssp-core` validates and interprets, and what a run names by id and version. Its prior art is algo_engine's `risk_engine` (`~/PROJECTS/algo_engine/backend_engine/src/risk_engine/`: `config.rs`, `strike.rs`, `evaluator/`) and AlgoTest's builder; a coding agent checks a semantic this plan leaves terse against algo_engine's evaluator before inventing one. The worked examples are in [strategy-spec-examples.md](strategy-spec-examples.md) (§10).

## 1. What it is, and the order of evaluation

A strategy document is JSON: `snake_case` keys, enums tagged serde-style (`"type": "…"`), unknown fields refused. **Money is integer paise; a percentage is a number of percent** (`25` is 25%); times are `"HH:MM:SS"` IST; a duration is `"90s"`, `"5m"`, `"2h"`. The only rupee numbers anywhere are literals inside an expression string (§8), which a person writes.

**Each second *t*** (each bar close in OHLC mode), for a strategy with an open day, the interpreter runs these steps in this order. Order matters: it makes a run deterministic and puts exits before entries.

1. **Fill** the orders decided at *t − 1* at the touch of *t* (the simulator's §4; SIM-1). Fills are applied in the order the orders were decided.
2. **Mark** every open position to *t* (its MTM).
3. **Leg risk** (§5), legs in document order: stop-loss, target, trailing updates, lock-and-trail, trail-to-breakeven. A breach queues an exit.
4. **Overall risk** (§6): MTM stop-loss, target, trailing, lock, daily limits. A breach queues an exit of every open leg.
5. **Re-entries and lazy legs** (§7) whose trigger happened at step 3 or 4 of an earlier second, and whose waiting condition holds at *t*.
6. **Entries** (§3, §7, §8): at `timing.entry`'s second or inside its range, momentum or breakout or condition satisfied; for a BTST or positional strategy, the day's filters passed (an intraday strategy's filters apply after the run, §3).
7. **Time exits** (§3): `exit_time`, the session's end, the positional exit day.

Every order queued at steps 3 to 7 is decided at *t* and fills at *t + 1*. Nothing at *t* reads data after *t* (RULES.md rule 6; the simulator's §3). A leg that cannot be resolved (no strike satisfies its rule, its price is unknown at *t*) is not entered; an event records why (§9, the simulator's §10).

## 2. The top level

```json
{
  "schema_version": 1,
  "id": "stg_01JB…",
  "version": 3,
  "name": "NIFTY 09:20 short straddle",
  "owner": "usr_01JA…",
  "description": "free text",
  "kind": "builder",
  "underlying": { "type": "index", "name": "NIFTY" },
  "data_mode": "per_second",
  "bar_timeframe": null,
  "session": { "start": "09:15:00", "end": "15:30:00" },
  "strategy_type": { "type": "intraday" },
  "capital": { "source": "run" },
  "selection_price": "ltp",
  "on_unresolved_leg": "skip_day",
  "parameters": {},
  "timing": {}, "filters": {}, "legs": [], "lazy_legs": [],
  "leg_settings": {}, "overall_risk": {}, "overall_reentry": null,
  "entry": {}, "exit_conditions": [],
  "slippage": { "pct_of_premium": null }
}
```

| Field | Values | Meaning |
| --- | --- | --- |
| `schema_version` | `1` | The document format. A later release still reads 1 (RULES.md rule 9). |
| `id`, `version`, `owner` | server-assigned | Every save makes a new `version`; a run names `id` and `version` (SPEC-3). Never edited by the client. |
| `underlying` | `{"type":"index","name":"NIFTY"\|"BANKNIFTY"\|"FINNIFTY"\|"MIDCPNIFTY"\|"SENSEX"\|"BANKEX"}` or `{"type":"stock","symbol":"M&M"}` | One underlying per strategy in v1. A stock's symbol is tickvault's `tradingsymbol` verbatim. |
| `data_mode` | `"per_second"`, `"ohlc"`, `"hybrid"` | ENG-3, ENG-4. A run may not change it: the document's conditions depend on it (§8). |
| `bar_timeframe` | `null`, or `"1m"`, `"3m"`, `"5m"`, `"10m"`, `"15m"`, `"30m"`, `"60m"`, `"1d"` | The candle size in `"ohlc"` and `"hybrid"` mode (the broker's timeframes: tickvault's historical design lists these). Required there, `null` in `"per_second"`. |
| `session` | two times | The strategy's own window inside the day's grid (REP-2). Nothing is decided outside it. |
| `strategy_type` | `{"type":"intraday"}`, `{"type":"btst","exit_next_day_at":"09:20:00"}`, `{"type":"positional","entry_dte":4,"exit_dte":0,"exit_at":"15:15:00"}` | Intraday squares off by `timing.exit_time`; BTST holds to the next trading day's `exit_next_day_at`; positional enters on the day whose DTE is `entry_dte` and exits on the day whose DTE is `exit_dte`. DTE counts calendar days (ENG-9), so a DTE that falls on a weekend or a holiday matches no session: the strategy does not enter in that cycle (or, for `exit_dte`, exits on the last session before it), and the editor warns `W_DTE_NO_SESSION` when the usual expiry weekday makes it so. See the simulator's §2 for the one-expiry limit. |
| `capital` | `{"source":"run"}` | The capital is a figure entered for each run, stated beside every ratio (ANA-7). v1 accepts only `"run"`; return on margin is a later feature. |
| `selection_price` | `"ltp"`, `"mid"` | Which price the premium and delta rules of §4 read. No default: the editor pre-selects LTP visibly. |
| `on_unresolved_leg` | `"skip_day"`, `"skip_leg"` | When a leg cannot be resolved at entry: skip the whole strategy for the day, or enter the others. |
| `slippage.pct_of_premium` | `null` or a number ≥ 0 | SIM-3: the strategy's own slippage, a percentage of the premium of the leg traded (a sale books that much less, a purchase that much more). It is not part of the simulation: it is the base view's `slippage_pct_ppb`, applied after the run to the stored fills and changeable there without a rerun (ANA-6; the simulator's §5). `null` shows it as unset in the result; it is never read as 0 silently. |

**Parameters and sweeps.** Any number in the document may instead be `{"param": "name"}`, resolved from `parameters`:

```json
"parameters": {
  "sl_pct":     { "value": 25, "sweep": { "from": 15, "to": 40, "step": 5 } },
  "entry_time": { "value": "09:20:00", "sweep": { "values": ["09:20:00", "09:30:00", "09:45:00"] } }
}
```

used as `"timing": { "entry": { "at": { "param": "entry_time" } }, … }`.

A plain run uses `value`; a sweep (the analytics plan §4) takes the Cartesian product of every `sweep`, each combination a trial recorded under VAL-1. A parameter may hold a number, a time, a duration or one of a field's enum values; its type is checked against every place it is used (§9).

## 3. Timing and filters

```json
"timing": {
  "entry": { "at": "09:20:00" },
  "exit_time": "15:15:00",
  "no_reentry_after": "14:45:00"
},
"filters": {
  "dte":            [0, 1, 2],
  "weekdays":       ["mon", "tue", "wed", "thu", "fri"],
  "vix":            { "op": "above", "value_x100": 1500, "at": "entry" },
  "regimes":        { "vix_bucket": ["low", "mid"] },
  "excluded_dates": ["2026-08-15"]
}
```

**Timing** (SPEC-4: set per strategy in the builder):

| Field | Values | Meaning |
| --- | --- | --- |
| `entry` | `{"at":"09:20:00"}` or `{"between":["09:20:00","10:30:00"]}` | **At an exact time:** the entry is decided at that second; if that second was not captured for the sources the legs need, at the first captured second after it, with the delay recorded on the day (rule 5: nothing is decided on an old frame). **Within a range:** the entry is decided at the first captured second in the range at which the strategy's entry conditions hold (§7, §8); if they never hold in the range, the strategy does not enter that day. The range's end is the last second a first entry may be decided. |
| `exit_time` | a time | Every open leg's exit is decided at this second (step 7); an intraday strategy squares off here. |
| `no_reentry_after` | a time or `null` | Stops re-entries and lazy legs (§7); `null` lets them run to `exit_time`. |

An entry that waits for something (a leg's `momentum`, overall momentum, a range breakout, a condition) needs a range: with `at` it would have one second to happen in, so it is refused (`E_ENTRY_WINDOW`, §9). `{"type":"at_time"}` works with either form.

**Filters** have the same shape as an adjustment's settings (ANA-6; the simulator's §10), and **for an intraday strategy they are applied after the run**: the run trades every day its other rules allow, stores each day's values at its entry, and the strategy's `filters` become the run's base view, which the user can change on the result without running the test again. A BTST or positional strategy evaluates them inside the run, at the day's start or its entry second, because its open position changes what a later day does; changing them there means a new run.

| Filter | Values | Keeps a day when |
| --- | --- | --- |
| `dte` | a list of DTEs, or `null` | its DTE is in the list. DTE is the day's chain's expiry date minus the date in calendar days, 0 on expiry day (ENG-9, the simulator's §2). DTE 0 to 6 is the operator's day-wise filter (ANA-1); the editor offers "0–6" and "expiry day only" as shortcuts that write the list. |
| `weekdays` | `mon` … `fri`, or `null` | its weekday is listed. |
| `vix` | `op`: `"above"` or `"below"`; `value_x100` (India VIX × 100, as the archive stores it); `at`: `"entry"` or `"day_open"`; or `null` | India VIX at the day's first entry second (or its first captured second) is greater than the value (`above`) or lower than it (`below`). A day exactly at the value, or with VIX unknown at that point, is not kept (rule 5). |
| `regimes` | a map from a rule regime (`"vix_bucket"`, `"realised_vol_tercile"`, `"trend"`) to the labels kept, or `null` | its label at the entry second is listed. Labels are **causal** only: a label at *t* uses data up to *t* (the analytics plan §6). Smoothed regime probabilities never feed a filter. |
| `excluded_dates` | dates, or `null` | it is not listed: the operator's own event days (a Budget day, an RBI policy day). |

A day a filter removes is counted under that filter's name, so the result shows how many days each filter removed; inside the run (BTST, positional) the day is recorded as `filtered`.

**The entry** is exactly one of: `{"type":"at_time"}` (every leg at `timing.entry`, or as its own `momentum` allows), `{"type":"overall_momentum",…}` and `{"type":"range_breakout",…}` (§7), or `{"type":"condition","expr":"…","max_entries":3}` (§8). A condition entry fires on its **rising edge**: when the expression becomes *true* after a second at which it was not (unknown counts as not true), so a level that stays true does not re-enter after every exit; `max_entries` caps a day's entries.

## 4. Legs and strike selection

```json
"legs": [
  {
    "id": "ce_short",
    "instrument": { "type": "option", "side": "CE" },
    "action": "sell",
    "lots": 1,
    "strike": { "type": "strike_type", "selection": "ATM" },
    "risk": {},
    "reentry": null,
    "momentum": null,
    "on_stop_loss": { "open_lazy": [] },
    "on_target": { "open_lazy": [] }
  }
]
```

**Instruments.** `{"type":"option","side":"CE"|"PE"}` for the underlying index's chain; `{"type":"future","slot":"current"|"mid"|"far"}` for an index future (from `INDICES_FnO`, which starts 2026-08-10) or a stock future (from `STOCKS`); `{"type":"equity"}` for a stock's cash leg. **Stock options do not exist in the archive** (the `STOCKS` file holds spot and futures only), so a stock strategy has no option legs (§11). `lots` is an integer ≥ 1; the quantity is `lots × lot size`, the lot size from the admin table for that day (SIM-4).

**Strike rules.** Every one of algo_engine's `StrikeCriteria` variants is kept, with its fields; the side comes from the leg's `instrument.side` (algo_engine repeated it as `option_type` in each variant). Two are added (SPEC-1).

| `type` | algo_engine variant | Fields | Resolves to |
| --- | --- | --- | --- |
| `strike_type` | `StrikeType { selection, option_type }` | `selection`: `"ATM"`, `"ITM1"`…`"ITM20"`, `"OTM1"`…`"OTM20"` | ATM is the listed strike nearest the spot at *t* (a tie takes the lower strike); ITM*n*/OTM*n* are *n* listed strikes away, ITM below ATM for a CE and above it for a PE. |
| `premium_range` | `PremiumRange { lower, upper, option_type }` | `lower_paise`, `upper_paise` | Among strikes whose price lies in the range, the one nearest ATM. |
| `closest_premium` | `ClosestPremium { target, option_type }` | `target_paise` | The strike whose price is nearest the target; a tie takes the one nearer ATM. |
| `premium_gte` | `PremiumGte { threshold, option_type }` | `threshold_paise` | The farthest-OTM strike whose price is ≥ the threshold. |
| `premium_lte` | `PremiumLte { threshold, option_type }` | `threshold_paise` | The nearest-ATM strike whose price is ≤ the threshold. |
| `straddle_width` | `StraddleWidth { multiplier, direction, option_type }` | `multiplier` (number), `direction`: `"up"`, `"down"` | ATM ± multiplier × (ATM CE + ATM PE price), rounded to the nearest listed strike. |
| `closest_delta` | `ClosestDelta { target, option_type }` | `target` (e.g. `0.25`; a PE's delta is compared as its absolute value) | The strike whose delta (the simulator's §8) is nearest the target. |
| `delta_range` | `DeltaRange { lower, upper, option_type }` | `lower`, `upper` | Among strikes whose absolute delta lies in the range, the one nearest the range's middle. |
| `exact_strike` | added | `strike_paise` | That strike, if the day's chain lists it at *t*. |
| `chain_pick` | added | `mode`: `"offset"` with `steps` (signed, from ATM), or `"exact"` with `strike_paise`; `picked_on`: the date and second the user clicked | A call or put clicked on the chain panel of a replay. The user chooses whether the click means "this many strikes from ATM" (portable to every day) or "this exact strike". `picked_on` is provenance only. |

**Every rule reads the frame's own strike axis at *t*** (RULES.md rule 5): never a position in another frame. A rule that finds no strike in the day's ATM ± 50 window, or needs a price or a delta that is unknown at *t* (bid 0, IV undefined), leaves the leg unresolved (§1). Prices are read at `selection_price`.

## 5. Leg risk

```json
"risk": {
  "stop_loss":  { "type": "pct", "value": { "param": "sl_pct" } },
  "target":     { "type": "points", "value_paise": 4000 },
  "trailing":   { "x": { "type": "pct", "value": 10 }, "y": { "type": "pct", "value": 5 } },
  "timed_trailing": { "start_after": "30m" },
  "lock_and_trail": { "lock_at_paise": 2000, "lock_profit_paise": 500, "trail_every_paise": 1000, "trail_by_paise": 500 },
  "check_on": { "type": "ltp" }
},
"leg_settings": {
  "square_off": "partial",
  "trail_to_breakeven": { "mode": "all_legs" }
}
```

| Field | Types | Meaning |
| --- | --- | --- |
| `stop_loss`, `target` | `{"type":"pct","value"}` (of the entry price); `{"type":"points","value_paise"}`; `{"type":"premium","level_paise"}` (an absolute price level); `{"type":"expr_at_entry","expr","as":"points"}` (a distance computed once, at the entry decision, from an expression: an ATR stop) | For a sold leg the stop is above the entry and the target below; for a bought leg the reverse. The entry price is the leg's fill price (SIM-1). |
| `trailing` | `x`, `y`, each `pct` or `points` | For every X the price moves in the leg's favour from entry, the stop moves Y in the same direction. Never loosens. |
| `timed_trailing` | `start_after` | Trailing starts only this long after entry (algo_engine's `TimedTrailing`). |
| `lock_and_trail` | four amounts in paise | When the leg's profit reaches `lock_at`, the stop moves to lock `lock_profit`; then for every further `trail_every`, it moves `trail_by`. |
| `check_on` | `{"type":"ltp"}`, `{"type":"touch"}` (the price the exit would trade at: the ask for a sold leg, the bid for a bought one) or `{"type":"candle_close","timeframe":"1m"}` | When a breach counts (§7, last paragraph). |
| `leg_settings.square_off` | `"partial"`, `"complete"` | A leg's stop exits that leg only, or every leg (algo_engine's `square_off_mode`). |
| `leg_settings.trail_to_breakeven` | `null`, `{"mode":"all_legs"}`, `{"mode":"sl_legs_only"}` | When one leg's stop is hit, the other open legs' stops move to their entry prices; `sl_legs_only` moves only legs that have a stop. |

A breach is judged on the leg's own price at `check_on`; the exit fills at the next second's touch like any order (SIM-1), so a stop can fill worse than its level. The slippage of §5 of the simulator reports how much.

## 6. Overall (MTM) risk

```json
"overall_risk": {
  "stop_loss":  { "type": "mtm", "value_paise": -500000 },
  "target":     { "type": "premium_pct", "value": 60 },
  "trailing":   { "x_paise": 100000, "y_paise": 50000 },
  "lock_and_trail": { "lock_at_paise": 300000, "lock_profit_paise": 100000, "trail_every_paise": 50000, "trail_by_paise": 25000 },
  "daily_limits": { "max_loss_paise": 800000, "max_profit_paise": null },
  "hybrid_stop_loss": null,
  "check_on": { "type": "ltp" }
},
"overall_reentry": { "on": "stop_loss", "type": "re_asap", "max_count": 1 }
```

The strategy's MTM is the sum of every leg's realised and unrealised P&L for the day (since entry, for BTST and positional). `stop_loss` and `target` take `{"type":"mtm","value_paise"}` or `{"type":"premium_pct","value"}` (a percentage of the combined premium at entry). `trailing` and `lock_and_trail` work as in §5 on the MTM. `daily_limits` stop all new entries and exit everything when reached (algo_engine's `DailyLimitsConfig`). `hybrid_stop_loss` keeps algo_engine's fields (`mode`, `activation_decay_percent`, `base_sl`, `hard_sl`, `trail_down_with_profit`): the base stop applies until the combined premium has decayed by `activation_decay_percent`, then the hard stop, trailing down with profit if asked; the build checks this reading against `evaluator/overall.rs` and records any difference. `overall_reentry` re-enters the whole strategy after an overall exit, with §7's types. **After an overall exit, no leg re-entry and no lazy leg fires** for the rest of the day; only `overall_reentry` can re-enter.

## 7. Re-entry, momentum, lazy legs and range breakouts

**Re-entry** of a leg after its stop-loss or target: `"reentry": {"on":"stop_loss"|"target"|"both","type":…,"max_count":2}`, never after `no_reentry_after`.

| `type` | Waits for | Then |
| --- | --- | --- |
| `re_asap` | nothing | Re-resolves the strike by the leg's rule and enters at the next second. |
| `re_asap_reverse` | nothing | The same, with the opposite action. |
| `re_cost` | the same contract's price to come back to the leg's original entry price | Re-enters that same contract. |
| `re_cost_reverse` | the same | Enters that contract with the opposite action. |
| `re_momentum` | the leg's `momentum` condition, measured afresh | Re-resolves the strike, waits for momentum, enters. Without a `momentum` on the leg it behaves as `re_asap` (AlgoTest's rule). |
| `re_momentum_reverse` | the same | With the opposite action. |

**Simple momentum** on a leg: `"momentum": {"type":"pct_up"|"pct_down"|"points_up"|"points_down","value":…}`. At the start of `timing.entry`'s range the strike is resolved and its price noted; the leg enters when its price has moved that much from the noted price, before the range ends. **Overall momentum**: `"entry": {"type":"overall_momentum","on":"combined_premium","move":"points_down","value_paise":2000}` enters every leg when the combined premium of all legs moves that much.

**Lazy legs** are defined in `lazy_legs` (same shape as `legs`) and are not entered at the start. A leg's `on_stop_loss.open_lazy` or `on_target.open_lazy` names the lazy legs its event opens, each resolved at that moment.

**Range breakout**: `"entry": {"type":"range_breakout", …}`

```json
{ "type": "range_breakout", "kind": "intraday", "source": "spot",
  "range_start": "09:15:00", "range_end": "09:30:00",
  "breakout": "either", "buffer": { "type": "points", "value_paise": 500 },
  "on_high": { "open": ["ce_long"] }, "on_low": { "open": ["pe_long"] },
  "stop_loss_at_range": "opposite_end", "check_on": { "type": "ltp" } }
```

The range is the high and low of `source` (`"spot"`, `"future"`, or a leg's premium) between `range_start` and `range_end`; it exists only after `range_end`'s second has passed (rule 6). A breakout counts inside `timing.entry`'s range, which starts at or after `range_end` (`E_TIME_ORDER`). `kind` `"btst"` draws the range on the previous day and trades the next; `"positional"` takes `range_days`. `stop_loss_at_range: "opposite_end"` sets each opened leg's stop at the other side of the range (AlgoTest's range-based stop-loss).

**LTP or candle close.** With `check_on` `{"type":"ltp"}`, a stop, target, momentum or breakout counts on the second the price crosses. With `{"type":"candle_close","timeframe":"1m"}`, it counts only when the bar containing the crossing closes beyond the level, and is decided at the first second after the bar's last second, when the bar becomes visible (RULES.md rule 6; the simulator's §3), so it fills one second later than AlgoTest's candle-close rule would. Bars are BAR-3's derived bars in per-second mode and the broker's candles in OHLC mode.

## 8. The expression language

Conditions a menu cannot express are expressions: `"entry": {"type":"condition","expr":"…"}` and `"exit_conditions": [{"expr":"…","exit":"all"}]`. The `expr` module parses them once, type-checks them against the data mode, and evaluates them each second.

```
expr   := or
or     := and ("or" and)*
and    := not ("and" not)*
not    := "not" not | cmp
cmp    := sum (op sum)?        op := "<" "<=" ">" ">=" "==" "!=" "crosses_above" "crosses_below"
sum    := term (("+" | "-") term)*
term   := unary (("*" | "/") unary)*
unary  := "-" unary | post
post   := atom ("[" int "]" | "." ident)*        a[n] is the value n samples ago; .field selects
atom   := number | time | duration | string | ident | ident "(" args? ")" | "(" expr ")"
```

**Types:** number (`f64`), bool, time, duration, string, and **series** of each, which carry their own sampling clock: the second, a derived bar of a timeframe (BAR-3, per-second mode only), or a broker candle (OHLC and hybrid mode). Prices in expressions are **rupees** (the only place rupees are written; they are compared exactly against paise ÷ 100).

**Series:** `spot` (the chain file's spot for an index, SRC-6; the equity's LTP for a stock), `future("current"|"mid"|"far")`, `vix`, `option("atm+2","CE").ltp` (a strike reference in steps from ATM at *t*), `leg("ce_short").premium`, `leg("ce_short").pnl`, `combined_premium`, `mtm`, `bar(spot,"5m")` and `candles(spot,"5m")` with `.open .high .low .close .volume`, the scalars `time`, `dte`, `weekday`, and `param("name")`, which reads a parameter of §2 (so a sweep reaches inside an expression).

**Indicators** (every parameter written out; the editor pre-fills the conventional value visibly, rule 7):

| Name and parameters | Returns | Needs |
| --- | --- | --- |
| `sma(s, n)`, `ema(s, n)`, `wma(s, n)` | series | any number series |
| `vwap(b)` | series, reset at the session start | bars with volume: futures and stocks; an index has no volume (§9) |
| `rsi(s, n)` | series 0–100 | |
| `macd(s, fast, slow, signal)` | `.line .signal .hist` | |
| `atr(b, n)` | series | bars (high, low, close) |
| `bollinger(s, n, k)` | `.upper .mid .lower` | |
| `supertrend(b, n, multiplier)` | `.line .direction` | bars |
| `adx(b, n)` | `.adx .plus_di .minus_di` | bars |
| `stoch(b, k_n, k_smooth, d_n)` | `.k .d` | bars |
| `donchian(b, n)` | `.upper .mid .lower` | bars |
| `pivot(s, "classic"\|"camarilla"\|"fibonacci")` | `.p .r1 .r2 .r3 .s1 .s2 .s3` | the previous trading day's high, low and close of `s` |
| `opening_range(s, start, end)` | `.high .low` | known only after `end` |
| `realised_vol(s, n, every)` | annualised volatility of log returns sampled `every` (e.g. `"1m"`), over `n` samples | |
| `iv(option(…))`, `delta(option(…))` | number | the simulator's §8; unknown when IV is undefined |
| `iv_rank(n_days)` | 0–100 | ATM IV at the last captured second of each of the previous `n_days` days present |
| `oi_change(option(…)\|future(…), since)` | number | `since`: `"day_open"` or a duration |
| `pcr("oi"\|"volume", "all"\|"atm_n", n)` | number | the frame's own axis at *t* |

**Evaluation never looks ahead** (rule 6): a bar series has a value only for bars that have closed; an expression mixing seconds and bars uses each bar series' last closed bar. **Unknown propagates:** warm-up, a gap, an undefined IV give *unknown*, never 0; `and`, `or` and `not` follow three-valued logic, and an entry or exit needs *true*. `a crosses_above b` is an **event**: true only at the first second its sample (the second, or the bar that just became visible) shows `a[1] <= b[1]` and `a > b`, all four known; a comparison such as `a > b` is a **level**, holding until the next sample.

## 9. Validation

The `spec` module validates on every save and before every run, and returns every error at once, each `{"code","path","message"}` (`path` is a JSON pointer, e.g. `/legs/0/strike`). Warnings (`W_…`) save; errors (`E_…`) do not.

| Code | When |
| --- | --- |
| `E_SCHEMA_VERSION`, `E_UNKNOWN_FIELD`, `E_TYPE` | an unsupported version, a field not in this plan, a value of the wrong type |
| `E_SESSION`, `E_TIME_ORDER` | session start ≥ end; an entry time, or a range's end, at or after `exit_time`; a range whose start is not before its end; a time outside the session; a breakout's entry range starting before its `range_end` |
| `E_ENTRY_WINDOW` | a momentum, overall momentum, range breakout or condition entry with `timing.entry` `at` instead of `between` (§3) |
| `E_NO_LEGS`, `E_TOO_MANY_LEGS`, `E_LEG_ID` | no legs and no lazy legs; more than 10 legs (AlgoTest's limit, kept); a duplicate or unknown leg id |
| `E_STRIKE_FOR_NON_OPTION`, `E_STOCK_OPTION` | a strike rule on a future or equity leg; an option leg on a stock underlying |
| `E_BAR_TIMEFRAME` | `bar_timeframe` missing in `"ohlc"`/`"hybrid"` mode, or set in `"per_second"` |
| `E_PARAM_UNKNOWN`, `E_PARAM_TYPE`, `E_SWEEP` | a `{"param"}` naming nothing; a parameter used as two types; `from > to`, `step ≤ 0`, or more trials than `SSP_MAX_TRIALS_PER_SWEEP` |
| `E_EXPR_PARSE`, `E_EXPR_TYPE` | with the character offset and what was expected |
| `E_SERIES_FOR_MODE` | `bar()` in OHLC mode, `candles()` in per-second mode |
| `E_INDICATOR_INPUT` | `vwap` on an index, `atr` on a non-bar series, a non-positive length |
| `E_ENTRY_KIND` | more than one of momentum, overall momentum, range breakout and condition as the entry |
| `E_DTE` | a DTE outside 0–30, or `entry_dte < exit_dte` |
| `E_FILTER` | a VIX filter with a negative value or an unknown `op` or `at`; an unknown regime or label; a weekday or date that is not one |
| `E_SLIPPAGE` | a negative `pct_of_premium` |
| `W_SLIPPAGE_UNSET` | `pct_of_premium` is `null` (SIM-3); it can still be set on the result after the run |
| `W_FUTURES_FROM` | an index future leg: `INDICES_FnO` starts 2026-08-10, so earlier days have none |
| `W_ONE_EXPIRY` | a positional or BTST option strategy whose hold could cross its expiry (the simulator's §2) |

## 10. Worked examples

Two complete documents and how each evaluates, second by second, are in [strategy-spec-examples.md](strategy-spec-examples.md): **A**, a NIFTY short straddle with leg stop-losses and re-entry at cost; **B**, a NIFTY current-month futures EMA crossover on 5-minute derived bars with an ATR stop.

## 11. Not in v1

- **Stock options:** not in the archive.
- **More than one expiry per underlying, calendar and diagonal spreads:** the archive holds one expiry per index per day (the simulator's §2).
- **Adjustments that shift or roll legs as the market moves,** delta-neutral rebalancing, and Greeks-driven hedges: out of the builder's scope for now. No strategy is written in code (ENG-2), so they wait for a builder feature of their own.
- **Portfolios of strategies** run together with shared capital, and strategies on more than one underlying.
- **Snippets of custom script inside a builder document** (algo_engine's `CustomScriptBuilder`): out of scope; no user code runs (ENG-2).
- **Expressions on a bar that has not closed.**
- **Return on margin** (ANA-7: a later feature of its own) and anything that places an order (RULES.md rule 1).

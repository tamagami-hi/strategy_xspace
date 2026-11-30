# The expression language

**Status: written 2026-11-29 from the code at `1eac4dc` (`ssp-core::expr`, its parser, type checker and indicators), checked against [strategy-spec](../engine/next/strategy-spec.md) §8; corrected to the code as it changes (RULES.md rule 21).** Expressions are what the New strategy page's free-text boxes hold. They appear in three places of the document ([strategies.md](strategies.md)):

- a **condition entry**, `"entry": {"type":"condition","expr":"…","max_entries":3}`, which must be true or false and enters on its rising edge;
- each side of a **condition entry with sides**, `"entry": {"type":"condition_sides","max_entries":1,"sides":[{"expr":"…","open":[…]}, …]}`, true or false, which enters on its own rising edge and opens that side's legs;
- an **exit condition**, `"exit_conditions": [{"expr":"…","exit":"all"}]`, true or false, which exits every open leg while true;
- a leg's **`expr_at_entry` stop or target**, `{"type":"expr_at_entry","expr":"…","as":"points"}`, which must be a number: a distance in paise, rounded to the nearest paisa and fixed once at the leg's entry decision. Unknown or not above 0 then, the leg is unresolved (`level_unknown`).

Each expression is parsed and type-checked when the strategy is saved, and compiled once per run or trial.

## Writing one

- **Names** are lower case: letters, digits and `_`, starting with a letter or `_`. Upper case appears only inside strings (`"CE"`).
- **Strings** are in double quotes; `\"` and `\\` are the only escapes.
- **Numbers:** `25`, `0.5`, `24987.35`. A negative number is written with a minus sign, `-5000`.
- **Times:** `09:20:00`, IST, always with seconds.
- **Durations:** digits followed at once by `s`, `m` or `h`: `90s`, `15m`, `2h`. There is no `d`.
- **Booleans:** `true`, `false`. There are no comments.
- **Size:** at most 1,023 tokens (the parser counts an end-of-expression token among its 1,024) and 64 levels of nesting.

**Operators**, loosest first: `or`; `and`; `not`; one comparison (`<` `<=` `>` `>=` `==` `!=` `crosses_above` `crosses_below`); `+` `-`; `*` `/`; a leading `-`; then `x[n]` (the value *n* samples ago on `x`'s own clock, *n* a whole number written out) and `.field`. Parentheses group. A comparison takes two sides: `a < b < c` does not parse.

## Types and units

| Type | Holds | Comes from |
| --- | --- | --- |
| price | whole paise, exact | `spot`, an option's `.ltp` `.bid` `.ask` `.mid`, a future's `.ltp` `.bid` `.ask`, `straddle()`, `leg().premium` and `.pnl`, `combined_premium`, `mtm`, a bar's `.open` `.high` `.low` `.close`, and `lowest`, `highest`, `ago` of a price |
| number | a decimal | `vix`, `.iv`, `.delta`, `atm_iv`, `straddle_vwap()`, `.oi`, `.volume`, `dte`, every indicator, and any `*` or `/` |
| bool | true, false or unknown | comparisons, `and`, `or`, `not` |
| time, duration, string | | literals, `time`, `weekday`, `param()` |

A **series** is a price or a number with a clock: the second (every name that reads the market), a derived bar of a timeframe (`bar()`), or a broker candle (`candles()`). A literal, `time`, `dte`, `weekday` and `param()` are scalars and combine with a series at each of its samples.

**Rupees and paise.** You write rupees; the engine holds paise.

- A number literal beside a **price** (compared, added or subtracted) is read as rupees and converted exactly, at most 2 decimal places: `spot > 24987.35` compares against 2,498,735 paise, and `mtm < -5000` means a ₹5,000 loss. A number parameter beside a price is read the same way.
- **Literals worked together count as one literal** (SPEC-10). Arithmetic between number literals and number parameters alone is worked out exactly from their decimal text, so beside a price it is rupees too: `spot > 24900 + 50` compares against ₹24,950, `spot > param("level") - 25` sits ₹25 below the level, and `mtm < -(2500 + 2500)` means a ₹5,000 loss. The result must still come to at most 2 decimal places: `spot > 0.005 + 0.001`, `spot > 100 / 3` and `spot > 1 / 0` are refused (`E_EXPR_TYPE`). Beside a number it stays a number, so `spot * 2 > 150 + 50` compares with 200 paise. A length still takes one literal or parameter on its own: `sma(spot, 1 + 2)` is refused.
- `price + price` and `price - price` stay prices. Anything multiplied or divided, and every indicator, is a **number in paise**: `ema(spot, 20)` of a spot at ₹24,987 reads about 2,498,700.
- **So a literal beside an indicator is paise, not rupees.** `spot > ema(spot, 300) + 20` means 20 paise above the average, and `spot - ema(spot, 300) > 20` the same, because `spot - ema(…)` is a number. Write `+ 2000` for ₹20, or keep both sides prices: `spot > ago(spot, 15m) + 20` is ₹20.
- `vix` is India VIX as a plain number (15.25); `.iv` and `atm_iv` are fractions (0.15 is 15%); `.delta` is 0 to 1 for a call and 0 to −1 for a put.

**Comparisons.** Prices and numbers compare with each other; a time with a time (`time >= 10:00:00`); a duration with a duration; a string or a bool only with `==` and `!=` (`weekday == "tue"`).

**Unknown stays unknown.** Warm-up, a gap, a price of 0 in the file, an undefined IV or a division by zero give *unknown*, never 0. `and`, `or` and `not` use three-valued logic (`false and unknown` is false, `true or unknown` is true), and an entry or an exit needs *true*.

**No look-ahead.** At second *t* every series contributes its latest sample at or before *t*; a bar series contributes its last *closed* bar, so `bar(spot, "5m").close > 25000 and time > 10:00:00` changes only when a bar closes.

**Levels and events.** `a > b` is a level: it holds until the next sample. `a crosses_above b` is an event: true at the second at which either side has a new sample and, against the previous second either side had one, `a` was at or below `b` and is now above it, all four values known. `crosses_below` mirrors it, and each needs at least one series.

## Variables and contracts

| Name | Type | Reads |
| --- | --- | --- |
| `spot` | price series | an index's chain-file spot; a stock's equity LTP. It has no fields |
| `future("current"\|"mid"\|"far")` | contract | the future in that slot; `.ltp` `.bid` `.ask` `.oi` `.volume` |
| `option(ref, side)` | contract | `side` `"CE"` or `"PE"`; `ref` `"atm"`, `"atm+N"`, `"atm-N"` or `"strike:25000"` (rupees). A relative strike is re-resolved every second on the frame's own axis, and `+N` is *N* listed strikes **above** ATM whatever the side (OTM for a CE, ITM for a PE). Fields `.ltp` `.bid` `.ask` `.mid` `.oi` `.volume` `.iv` `.delta` |
| `straddle(ref)` | price series | a CE's plus a PE's LTP at one strike: `ref` as `option()`'s, or `"min"`, the strike whose CE + PE is cheapest among those with both priced (a tie takes the lower). `straddle("atm")` is the replay's `atm_straddle` line |
| `straddle_vwap(ref)` | number series (paise) | the straddle's VWAP by SPEC-8's formula: each session minute from 09:15 weighs its last straddle price (CE + PE) by the smaller of the two legs' traded volume in it, from the session's start. `ref` is `"atm"`, the ATM strike at each second with one total carried across its changes (the replay's `atm_straddle_vwap` line), or `"strike:25000"`, one strike (the replay's `straddle_vwap` line); any other `ref` is refused. At each second it reads the minutes that have ended, never the one still forming, and is unknown until a minute carries volume, so the session's first minute never does. `straddle("atm") > straddle_vwap("atm")` compares the straddle now with it |
| `atm_iv` | number series | the mean of the ATM CE's and PE's IV, a fraction: the replay's `atm_iv` line |
| `vix`, `vix("BANKNIFTY")` | number series | India VIX from NIFTY's chain file, or from the named index's chain file. The name is not checked at save: a misspelled index reads unknown for the whole run |
| `leg("id").premium`, `leg("id").pnl` | price series | an open leg's LTP, and its gross P&L, (LTP − fill) × quantity in your favour; unknown while the leg is not open |
| `combined_premium` | price series | the open legs' LTPs per unit, sold less bought; unknown with no leg open |
| `mtm` | price series | the strategy's MTM: the day's realised plus open gross P&L |
| `bar(s, "5m")` | bars | derived bars of `s`, timeframe `1m` `3m` `5m` `10m` `15m` `30m` `60m` `1d`; `s` is `spot`, a `future(…)` or an `option("strike:…", …)` (a relative strike has no one contract). Fields `.open` `.high` `.low` `.close` `.volume` |
| `candles(s, "5m")` | bars | broker candles: refused in a `per_second` run, and `ohlc` runs wait for C1, so not usable today |
| `time` | time | the second's time of day |
| `dte` | number | the day's DTE, calendar days to expiry |
| `weekday` | string | `"mon"` to `"sun"` |
| `param("name")` | the parameter's | a declared parameter ([sweeps.md](sweeps.md)): a number, a time, a duration or a string |

A contract with no field reads its LTP: `option("atm", "CE") > 150` compares the ATM call's LTP with ₹150. A contract read by name is unknown on a day the archive lacks its source; the run goes on.

## Indicators and functions

*n* counts samples on the input's own clock: `ema(spot, 20)` is 20 seconds, `ema(bar(spot, "5m").close, 20)` is 20 five-minute bars. *s* is any series of prices or numbers, *b* a `bar(…)`, *w* a duration. State on seconds starts afresh each day; state on bars carries across days, and the run warms it up from earlier days. **An unknown input sample sets an indicator back:** `ema`, `rsi`, `macd` and the Wilder averages start their seeding again from nothing, and `sma`, `wma` and `bollinger` stay unknown until the gap has left their window. Either way the indicator is known again only after *n* fresh samples (*n* + 1 for `rsi`), so `ema(leg("x").premium, n)` warms up again each time the leg goes flat and re-enters. Every indicator returns a number (paise when its input is a price), except `lowest`, `highest`, `ago` and `first_known`, which keep their input's type.

| Function | Returns | Known from |
| --- | --- | --- |
| `sma(s, n)`, `wma(s, n)` | the mean of the last *n* samples; weighted 1 (oldest) to *n* (newest) | the *n*-th sample |
| `ema(s, n)` | α = 2 / (n + 1), seeded with the SMA of the first *n* samples | the *n*-th sample |
| `rsi(s, n)` | Wilder's RSI, 0 to 100 | the (*n* + 1)-th sample |
| `macd(s, fast, slow, signal)` | `.line` = ema(fast) − ema(slow), `.signal`, `.hist`; *fast* below *slow* | `.line` the *slow*-th sample, the others *signal* − 1 later |
| `bollinger(s, n, k)` | `.mid` = sma, `.upper`, `.lower` = mid ± k × population SD; *k* above 0 | the *n*-th sample |
| `atr(b, n)` | Wilder's average true range | the *n*-th bar |
| `supertrend(b, n, m)` | `.line`, `.direction` (+1 up, −1 down); *m* above 0 | the bar after `atr` is known |
| `adx(b, n)` | `.adx`, `.plus_di`, `.minus_di` | `.plus_di` and `.minus_di` the (*n* + 1)-th bar, `.adx` the 2*n*-th |
| `stoch(b, k_n, k_smooth, d_n)` | `.k`, `.d` | *k_n* + *k_smooth* + *d_n* − 2 bars |
| `donchian(b, n)` | `.upper` (highest high), `.lower` (lowest low), `.mid` | the *n*-th bar |
| `vwap(b)` | the session's minute-weighted VWAP of *b*'s contract, the replay's VWAP line; bars of a future, an option or a stock, never an index's spot, which has no volume | the first minute that carries volume |
| `pivot(s, kind)` | `.p` `.r1` `.r2` `.r3` `.s1` `.s2` `.s3` from the previous trading day's high, low and close of *s*; *kind* `"classic"`, `"camarilla"` or `"fibonacci"`; *s* as in `bar()` | the day's start, when the previous day is in the archive and the run |
| `opening_range(s, start, end)` | `.high`, `.low` of a second series over `[start, end)`, two times | the first second at or after `end` |
| `lowest(s, w)`, `highest(s, w)` | the least or greatest known sample in [*t* − *w*, *t*): the current second is not in it | a known sample in the window |
| `ago(s, w)` | the sample at or before *t* − *w*; unknown when that sample is | a sample that old |
| `realised_vol(s, n, every)` | the sample SD of the last *n* log returns of *s* taken every `every`, annualised on session time; *n* from 2 | the (*n* + 1)-th sample |
| `iv(option(…))`, `delta(option(…))` | the option's Black-76 IV (a fraction) and delta | when IV is defined |
| `iv_rank(n_days)` | 100 × (ATM IV now − min) / (max − min), min and max over the previous *n_days* days' closing ATM IV | *n_days* earlier days with a known ATM IV |
| `oi_change(contract, since)` | OI now less OI at `since`: `"day_open"` or a duration ago; an option or a future | both known |
| `pcr(field, scope, n)` | puts ÷ calls of `"oi"` or `"volume"` over `"all"` strikes or `"atm_n"` (ATM and *n* each side); with `"all"` write any whole *n* | at once |
| `spike(series, w, days, settle)` | `.up`, `.down`: the spike score, below | 09:15 + `settle`, with `days` earlier sessions |
| `first_known(a, b, …)` | the first of its 2 to 8 arguments known at the second, all prices or all numbers; unknown when none is. A number literal beside a price argument is rupees, as in a sum, so `first_known(spot, 24987.35)` falls back to ₹24,987.35. A constant argument makes it always known, and beside numbers a constant is raw paise: `first_known(ema(straddle("atm"), 480), 100)` falls back to ₹1.00. A price cannot sit beside its own average, which is a number, so `first_known(spot, ema(spot, 300))` is refused. It runs on its arguments' clocks together, so a bar argument gives its last closed bar; it keeps no state of its own, and on bars the warm-up is its longest argument's | when any argument is |

Every length is a whole number from 1 to 1,000,000; every duration argument is above 0.

## The spike score

`spike(series, w, days, settle)` asks: how far has `series` risen (`.up`) or fallen (`.down`) within the last `w`, measured against how much it usually moves at this time of day, scaled to how busy today has been? SPEC-9 defines it; `ssp-core::expr::indicators::spike` builds it.

| Argument | Means |
| --- | --- |
| `series` | `"spot"`, `"atm_straddle"` (`straddle("atm")`), `"min_straddle"` (`straddle("min")`) or `"atm_iv"` |
| `w` | the window the rise is measured over, a duration (`15m`) |
| `days` | how many earlier sessions the time-of-day profile is learned from, a whole number (`20`) |
| `settle` | how long after 09:15 the score stays unknown, a duration above 0 (`5m`) |

How it is worked out:

1. **Minutes.** Each session minute from 09:15 takes the series' last known value in it, *x*ₘ. A minute's move is \|ln(*x*ₘ / *x*ₘ₋₁)\|.
2. **The profile *s*(*m*):** the usual size of a move at minute *m*, the mean move over the `days` most recent earlier sessions in the per-minute market table that are complete for the series (today's session length, and a known move at every minute after the first). Its log is smoothed by a least-squares fit of a constant and three sine and cosine pairs over the day, so the curve keeps the open's busy start and the quiet middle without each day's noise.
3. **Today's level *L*:** today's completed moves summed, over the profile summed across the same minutes. *L* = 1.4 means today has moved 40% more than usual so far.
4. **The score:** `.up` = ln(*x*ₜ / `lowest`(*x*, *w*)) ÷ (*L* × √Σ *s*(*m*)²), the sum over the minutes whose start lies in [*t* − *w*, *t*). `.down` uses ln(`highest`(*x*, *w*) / *x*ₜ). The denominator is how far a series moving at today's pace would usually wander over that window, so `.up >= 3` reads "a rise from the window's low three times that".

It is unknown before 09:15 + `settle`, with fewer than `days` complete earlier sessions in the table, with fewer than 7 minutes to fit, or before today has a completed move; on a stock it is `E_INDICATOR_INPUT`. A minute is read only after it has ended. **Read k as a scale, not a probability:** *s*(*m*) is a mean absolute move rather than a standard deviation, and the rise is measured from the window's lowest point, so the score is positive whenever the series is off its low and has no normal tail; a threshold is calibrated on data (the null in [sweeps.md](sweeps.md#worked-example-the-spike-test)). Which minutes count and which earlier sessions qualify are the readings Q-76 put to the operator, built as just described.

## Parameters inside an expression

`param("name")` folds to the trial's value when the expression is compiled, so a sweep reaches inside an expression ([sweeps.md](sweeps.md)). A parameter whose value is a JSON number is a number; a string `"HH:MM:SS"` is a time; a string such as `"15m"` is a duration; any other string is a string.

| Argument | May be `param("…")` | Example |
| --- | --- | --- |
| a threshold or factor in a comparison or arithmetic | yes, a number (rupees beside a price) | `spike(…).up >= param("k")` |
| a length: `sma` `ema` `wma` `rsi` `atr` `adx` `donchian` *n*, `macd`'s three, `bollinger` *n*, `supertrend` *n*, `stoch`'s three, `realised_vol` *n*, `iv_rank` *n_days*, `spike` `days`, `pcr` *n* | yes, a whole number | `ema(bar(future("current"), "5m").close, param("fast"))` |
| `bollinger` *k*, `supertrend` *m* | yes, a number above 0 | |
| a duration: `lowest` `highest` `ago` *w*, `realised_vol` `every`, `spike` `w` and `settle`, `oi_change` `since` | yes, `"15m"` | `spike("atm_iv", param("w"), param("days"), 5m)` with `"w": {"value": "15m", …}`, checked on the live app |
| a time: `opening_range` `start` and `end`, `time > …` | yes, `"09:30:00"` | |
| a string argument (`option()`'s ref and side, `straddle()`'s ref, `spike`'s series, `pivot`'s kind, `pcr`'s field and scope, `leg()`'s id, `future()`'s slot) | the code accepts a string parameter here; not yet tried on the live app | |
| `x[n]` | no: *n* is written out | |
| `bar()` and `candles()` timeframes | only `"1d"`: a minute timeframe such as `"5m"` is read as a duration, which the timeframe refuses, while `"1d"` is not a duration and stays a string | |

Every swept value is checked against every expression that reads it when the strategy is saved: a value an expression refuses is `E_PARAM_TYPE` at `/parameters/<name>/sweep`. An undeclared name inside an expression is `E_EXPR_TYPE` ("no parameter is named …").

## On the replay's charts

Every comparison and crossing in an entry or exit condition is drawn on the replay's charts as its two sides ([dashboard](../plans/next/dashboard.md) §9). A side goes on the chart whose units it has: a read of `spot`, `vix`, `straddle("atm")`, `straddle("strike:X")`, `straddle_vwap(…)` of those, `option("strike:X", side)` and its `.iv`, `atm_iv`, `future(slot)`, `leg("id").premium` or `mtm`, and anything built from one by a constant factor or offset, a sum or difference within one chart, or an indicator in its input's units (`sma`, `ema`, `wma`, `vwap`, `lowest`, `highest`, `ago`, `x[n]`, the bands of `bollinger`, `donchian`, `supertrend`'s line, `opening_range`, `pivot`, a bar's open, high, low and close). A constant is a level. A comparison with no such chart (`rsi(spot, 14) < 30`) gets a chart of its own, and one of times, text or booleans is not drawn. So `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)` is one line, "trailing line 1.02 * ema(straddle(\"atm\"), 3300)", on the ATM straddle chart. A line is in its colour where it is in force (it alone could make the condition true then, and the condition counts: an exit while a leg is open) and muted elsewhere, so in `A or (mtm >= param("lock") and B)` the line of `B` is in force only once the MTM reaches the lock. The second a condition fired is a circle on its line. A `first_known(…)` ladder draws each of its arguments as a muted rung, labelled by its length ("55 min") from the second it is known, and the trailing line in the colour of the rung it reads.

## Errors

Each message gives the character offset, counted from 0, and what was expected.

| Code | Examples |
| --- | --- |
| `E_EXPR_PARSE` | `expected ')'`, `expected a value`, a time such as `25:00:00`, an unclosed string, more than 1,024 tokens |
| `E_EXPR_TYPE` | `nothing is named foo`; `sma takes 2 argument(s)`; `no parameter is named k`; `no leg has the id x`; `a bar series needs .open .high .low .close or .volume`; `bars need one contract: a relative strike moves every second`; `24987.355 is not rupees of at most 2 decimal places`; `these numbers do not come to rupees of at most 2 decimal places` (`spot > 100 / 3`); `these two values cannot be compared`; `first_known takes 2 to 8 arguments`; `first_known takes all prices or all numbers`; `a condition is true or false` (an entry or exit that is a number); `a level's expression is a number of paise` (an `expr_at_entry` that is a condition) |
| `E_INDICATOR_INPUT` | `expected a whole length from 1 to 1000000`; `expected a positive duration`; `an index has no volume` (`vwap` on an index's spot); `atr reads a bar series`; `spike reads an index's per-minute market table` (a stock); `macd's fast length is below its slow one`; `a sample deviation needs 2 returns` |
| `E_SERIES_FOR_MODE` | at run creation: a `bar()` or `candle_close` in an `ohlc` run, or `candles()` in a `per_second` run |

## Worked examples

**A. The spike test's credit spreads.** Sell the ATM option and buy the fourth strike further out on the same side, when ATM IV spikes and the spot has moved toward the short strike over 15 minutes (a fade: the call credit enters after a rise, the put credit after a fall); enter between 09:20 and 15:00, exit at 15:15, no stops, k swept over 2, 3, 4 and 5. The call credit (the put credit uses `"PE"` legs and `spot < ago(spot, 15m)`):

```json
"parameters": { "k": { "value": 3, "sweep": { "values": [2, 3, 4, 5] } } },
"timing": { "entry": { "between": ["09:20:00", "15:00:00"] }, "exit_time": "15:15:00", "no_reentry_after": "15:00:00" },
"legs": [
  { "id": "ce_short", "instrument": { "type": "option", "side": "CE" }, "action": "sell", "lots": 1,
    "strike": { "type": "strike_type", "selection": "ATM" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } },
    "reentry": null, "momentum": null },
  { "id": "ce_hedge", "instrument": { "type": "option", "side": "CE" }, "action": "buy", "lots": 1,
    "strike": { "type": "strike_type", "selection": "OTM4" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } },
    "reentry": null, "momentum": null }
],
"entry": { "type": "condition", "max_entries": 3,
  "expr": "spike(\"atm_iv\", 15m, 20, 5m).up >= param(\"k\") and spot > ago(spot, 15m)" },
"exit_conditions": []
```

The score is unknown until 09:20 (`settle` 5m) and on any day with fewer than 20 complete earlier sessions in the per-minute table; `k` is a number compared with a number, so no rupees are involved; `spot > ago(spot, 15m)` compares two prices. The entry fires when the whole condition turns true, only while both legs are flat, at most three times a day. [sweeps.md](sweeps.md#worked-example-the-spike-test) has what the sweep and its random-entry null found.

Example E puts the put credit and the call credit in one strategy, with the IV score's later settings.

**B. A 5-minute EMA crossover on the current future, with an ATR stop** (the strategy spec's example B). One `future` leg, `"strike": null`, entered between 09:45 and 14:45:

```json
"entry": { "type": "condition", "max_entries": 3,
  "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_above ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))" },
"exit_conditions": [ { "exit": "all",
  "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_below ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))" } ],
"risk": { "stop_loss": { "type": "expr_at_entry", "as": "points",
  "expr": "param(\"atr_mult\") * atr(bar(future(\"current\"), \"5m\"), 14)" }, … }
```

Both sides are bar series, so the crossing can only happen at a bar's close; `atr` is in paise, so the stop's distance is paise per unit, fixed at the entry decision.

**C. An opening-range breakout with an IV condition.** Buy the ATM call when the spot breaks the first quarter hour's high while ATM IV is under 15%, between 09:30 and 14:30, and get out if the spot falls back through the range's low:

```json
"entry": { "type": "condition", "max_entries": 1,
  "expr": "spot crosses_above opening_range(spot, 09:15:00, 09:30:00).high and atm_iv < 0.15" },
"exit_conditions": [ { "exit": "all", "expr": "spot < opening_range(spot, 09:15:00, 09:30:00).low" } ]
```

The `range_breakout` entry does the first half from menus; the expression form lets it carry other conditions.

**D. A short straddle that leaves when premium jumps.** `at_time` at 09:20, ATM CE and PE sold, and one exit condition: get out when the straddle's premium has risen 30% above its lowest of the last 30 minutes.

```json
"exit_conditions": [ { "exit": "all", "expr": "combined_premium >= 1.3 * lowest(combined_premium, 30m)" } ]
```

`1.3 * lowest(…)` is a number in paise and `combined_premium` a price, so they compare directly.

**E. One book: the spike's put credit or call credit, chosen by the spot** (D42). One strategy sells the ATM PE and buys the fourth strike further out when ATM IV spikes with the spot falling, and sells the ATM CE and buys its fourth strike out when it spikes with the spot rising. The entry is a condition entry with sides ([strategies.md](strategies.md)): each side's expression enters on its own rising edge and opens only its own legs, so the two credits share one `max_entries`, one exit and one result. The IV score uses a 5-minute window and k = 2: [the IV coverage report](../engine/reports/2026-11-30/iv-coverage.md) found that the 15-minute, k = 3 score of example A caught fewer than half the operator's straddle-rule spikes on NIFTY, and a 5-minute window at k = 2 caught 24 of 26 (SENSEX needed k = 1.5 for 22 of 24). The exit is the 55-minute line of [the exits test](../engine/reports/2026-11-30/one-book-and-exits.md):

```json
"parameters": {
  "w": { "value": "5m" },
  "k": { "value": 2, "sweep": { "values": [1.5, 2, 2.5] } },
  "n": { "value": 3300, "sweep": { "values": [480, 780, 1260, 2040, 3300, 5340] } }
},
"timing": { "entry": { "between": ["09:20:00", "15:00:00"] }, "exit_time": "15:15:00", "no_reentry_after": "15:00:00" },
"legs": [
  { "id": "pe_short", "instrument": { "type": "option", "side": "PE" }, "action": "sell", "lots": 1,
    "strike": { "type": "strike_type", "selection": "ATM" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } }, "reentry": null, "momentum": null },
  { "id": "pe_hedge", "instrument": { "type": "option", "side": "PE" }, "action": "buy", "lots": 1,
    "strike": { "type": "strike_type", "selection": "OTM4" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } }, "reentry": null, "momentum": null },
  { "id": "ce_short", "instrument": { "type": "option", "side": "CE" }, "action": "sell", "lots": 1,
    "strike": { "type": "strike_type", "selection": "ATM" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } }, "reentry": null, "momentum": null },
  { "id": "ce_hedge", "instrument": { "type": "option", "side": "CE" }, "action": "buy", "lots": 1,
    "strike": { "type": "strike_type", "selection": "OTM4" },
    "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } }, "reentry": null, "momentum": null }
],
"entry": { "type": "condition_sides", "max_entries": 1, "sides": [
  { "expr": "spike(\"atm_iv\", param(\"w\"), 20, 5m).up >= param(\"k\") and spot < ago(spot, 15m)",
    "open": ["pe_short", "pe_hedge"] },
  { "expr": "spike(\"atm_iv\", param(\"w\"), 20, 5m).up >= param(\"k\") and spot > ago(spot, 15m)",
    "open": ["ce_short", "ce_hedge"] }
] },
"exit_conditions": [ { "exit": "all",
  "expr": "straddle(\"atm\") crosses_above 1.02 * ema(straddle(\"atm\"), param(\"n\"))" } ]
```

- **Which side.** At a spike the spot has either fallen over the last 15 minutes or risen, so at most one side's expression turns true; if both ever did in one second, the first listed that may enter (the put credit, while all four legs are flat) would. Each opens only its own two legs, and only while all four are flat, so the book never holds both credits.
- **One a day.** `max_entries` counts both sides, so 1 takes the day's first spike, whichever side it picks (the report's advice: about 7 IV signals a day at these settings).
- **The exit.** `ema(straddle("atm"), param("n"))` is a 3,300-second average of the ATM straddle, the 55-minute line (the Fibonacci lengths 8, 13, 21, 34, 55 and 89 minutes are the sweep's values). It is `crosses_above`, not `>`: right after a spike the straddle is already above its average, since the spike is what lifted it, so `straddle("atm") > 1.02 * ema(…)` would be true at the first second the spread is open and would exit at once. `crosses_above` waits for the straddle to fall back to the line and then rise through it again, the premium turning against the seller. The EMA is a number of paise and the straddle a price, so they compare directly, and `1.02` is a plain factor.
- **The straddle's VWAP, if wanted.** The operator's straddle rule also asks that the straddle closes above its VWAP. Adding `and straddle("atm") > straddle_vwap("atm")` to each side asks for that: `straddle_vwap("atm")` is the VWAP of the minutes ended by that second, the replay's `atm_straddle_vwap` line. It is not part of this example: the IV signal stands without the straddle premium.

The score is unknown until 09:20 and on any day without 20 complete earlier sessions in the per-minute table. Whether these settings pay as spreads is not yet known (the report's point 4).

**The Fibonacci ladder in place of one line** (D48, the operator's ask of 2026-11-30). Example E's exit trails one length all day. The ladder trails the longest of the six Fibonacci lines that is known at each second, stepping up as each longer one appears:

```json
"exit_conditions": [ { "exit": "all",
  "expr": "straddle(\"atm\") crosses_above 1.02 * first_known(ema(straddle(\"atm\"), 5340), ema(straddle(\"atm\"), 3300), ema(straddle(\"atm\"), 2040), ema(straddle(\"atm\"), 1260), ema(straddle(\"atm\"), 780), ema(straddle(\"atm\"), 480))" } ]
```

A second-clock EMA starts afresh at 09:15 and is known at its *n*-th sample, so with the straddle known every second the lines appear at about these times:

| Line | Samples | Known from about |
| --- | --- | --- |
| 8 minutes | 480 | 09:23 |
| 13 minutes | 780 | 09:28 |
| 21 minutes | 1,260 | 09:36 |
| 34 minutes | 2,040 | 09:49 |
| 55 minutes | 3,300 | 10:10 |
| 89 minutes | 5,340 | 10:44 |

- **Longest first.** `first_known` takes the first argument known, so the lines are listed longest first. Before 09:23 none is known and the exit cannot fire; from 09:23 it trails the 8-minute line, from 09:28 the 13-minute, and from 10:44 the 89-minute for the rest of the day. The plain 89-minute line gives no exit at all before 10:44 (the report's point 4).
- **The step can fire the exit.** When a longer line appears, the trailing line jumps to it at that second. So a crossing can come from the jump rather than from the straddle moving. It is likely while the straddle has been rising, since the longer, slower line sits lower then: a straddle just below the shorter line can be above the longer one, and `crosses_above` fires at the step though the straddle stood still. A unit test shows it: the straddle flat at ₹119.00, the line stepping from ₹119.33 down to ₹113.60. After a spike the straddle has risen and is falling back, which is that case, so an exit right at 09:28, 09:36, 09:49, 10:10 or 10:44 may be the step's rather than the straddle's. When the straddle has been falling, the longer line sits higher and a step lifts the line away, which cannot fire `crosses_above` on its own.
- **A gap starts the climb again.** An unknown straddle second sets every line back (the indicators' rule above), so the ladder is unknown for the next 8 minutes, then trails the 8-minute line and climbs as each longer line returns. A single 55-minute line would be unknown for 55 minutes after the gap. A longer line that is reset while a shorter one is known hands the trail to the shorter one at that second.
- **Parameters** work as before: each length takes one literal or `param()` on its own, and the factor can be a `param()` (`param("f") * first_known(…)`).
- **On the chart** its anchor is the ATM straddle ([chart-levels](../completed/chart-levels/chart-levels.md) §4), so the replay's levels carry it as one trailing line.

## What the language cannot express today

- **No exit a fixed time after entry.** No variable says when a leg entered or how long it has been held; `exit_time` and `time` are clock times, and `timed_trailing.start_after` only delays a trail. A partial substitute follows from the code but has not been tried on a run: `ago(leg("ce_short").premium, 30m) > 0` is true when that leg was open 30 minutes ago, so as an exit condition it closes about 30 minutes after the entry. Two cautions: a re-entry made within 30 minutes of an exit is exited at once, because the old leg was open 30 minutes earlier; and second-clock state restarts each day, so on a BTST or positional hold it fires 30 minutes into every session.
- **No value captured at entry.** Nothing remembers, say, ATM IV or the spot at the entry second, so "exit when IV has fallen 10% from its entry value" cannot be written. What is fixed at entry is the leg's own fill (which `pct` and `points` stops, `leg().pnl` and re-entry at cost measure from) and an `expr_at_entry` distance. "Exit when the short premium halves" is a `pct` target of 50.
- **No latched, multi-stage setups.** There is no state or memory beyond each input's own history, so "first X, then within N minutes Y" has no direct form. When X is a threshold on a number series, `highest(x, 10m) >= k` is true when *x* reached *k* at an earlier second within the last 10 minutes (the current second is not counted), so `highest(spike("atm_iv", 15m, 20, 5m).up, 10m) >= 3 and spot crosses_below ago(spot, 15m)` comes close; this follows from the code and is untried.
- **No exit of one leg** from an expression: `exit` is only `"all"`. A single leg leaves through its own stop, target or trail.
- **No bar that has not closed,** no broker candles until C1, and no `x[n]` with *n* from a parameter.
- **No user variables, functions, loops or comments,** and no stock options, second expiry, rolling adjustments, portfolios or code of your own (the strategy spec §11).

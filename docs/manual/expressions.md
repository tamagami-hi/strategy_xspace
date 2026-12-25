# The expression language

Expressions are what the New strategy page's free-text boxes hold. They appear in four places of the document ([strategies.md](strategies.md)):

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
- **Literals worked together count as one literal.** Arithmetic between number literals and number parameters alone is worked out exactly from their decimal text, so beside a price it is rupees too: `spot > 24900 + 50` compares against ₹24,950, `spot > param("level") - 25` sits ₹25 below the level, and `mtm < -(2500 + 2500)` means a ₹5,000 loss. The result must still come to at most 2 decimal places: `spot > 0.005 + 0.001`, `spot > 100 / 3` and `spot > 1 / 0` are refused (`E_EXPR_TYPE`). Beside a number it stays a number, so `spot * 2 > 150 + 50` compares with 200 paise. A length still takes one literal or parameter on its own: `sma(spot, 1 + 2)` is refused.
- `price + price` and `price - price` stay prices. Anything multiplied or divided, and every indicator, is a **number in paise**: `ema(spot, 20)` of a spot at ₹24,987 reads about 2,498,700.
- **So a literal beside an indicator is paise, not rupees.** `spot > ema(spot, 300) + 20` means 20 paise above the average, and `spot - ema(spot, 300) > 20` the same, because `spot - ema(…)` is a number. Write `+ 2000` for ₹20, or keep both sides prices: `spot > ago(spot, 15m) + 20` is ₹20.
- `vix` is India VIX as a plain number (15.25); `.iv` and `atm_iv` are fractions (0.15 is 15%); `.delta` is 0 to 1 for a call and 0 to −1 for a put.

**Comparisons.** Prices and numbers compare with each other; a time with a time (`time >= 10:00:00`); a duration with a duration; a string or a bool only with `==` and `!=` (`weekday == "tue"`).

**Unknown stays unknown.** Warm-up, a gap, a price of 0 in the file, an undefined IV or a division by zero give *unknown*, never 0. `and`, `or` and `not` use three-valued logic (`false and unknown` is false, `true or unknown` is true), and an entry or an exit needs *true*.

**No look-ahead.** At second *t* every series contributes its latest sample at or before *t*; a bar series contributes its last *closed* bar, so `bar(spot, "5m").close > 25000 and time > 10:00:00` changes only when a bar closes. **A value worked only from bars changes when one of its bars closes.** One on a single bar series keeps that series' clock and reads its last closed bar, which at the open is the previous day's. One worked from bars of two or more series runs on the second's clock: it is unknown each day until one of its bars closes, takes a sample only at a second when one of them closes, and at that close a slower series still gives its last closed bar, which may be the previous day's. So `bar(spot, "1m").close - bar(future("current"), "5m").close` is unknown from 09:15:00, and from 09:16:00 to 09:20:00 pairs today's one-minute closes with yesterday's last five-minute close. `lowest`, `ago`, `x[n]`, the indicators, `realised_vol` and `opening_range` over such a value see only its close seconds (`spike` reads only its named series, never such a value). A crossing of it with a second read, `spot crosses_above (bar(spot, "1m").close + bar(future("current"), "1m").close) / 2`, is still judged every second, against the value held since its last close.

**Levels and events.** `a > b` is a level: it holds until the next sample. `a crosses_above b` is an event: true at the second at which either side has a new sample, both sides are known, and at the last earlier sample where both were known `a` was at or below `b` and is now above it. `crosses_below` mirrors it, and each needs at least one series. **Across a gap:** if either side was unknown for a while (a capture gap, or `atm_iv` between closes in an `ohlc` run), the crossing fires at the first second both are known again if the sides swapped in the meantime, as long as the earlier pair is from the same session; nothing is filled in, so only the two real readings are compared. Each crossing that fires is logged with its gap, the seconds since that earlier pair, and the run's `run.json` lists the days on which one fired across a gap, each with its longest gap, longest first.

## Variables and contracts

| Name | Type | Reads |
| --- | --- | --- |
| `spot` | price series | an index's chain-file spot; a stock's equity LTP, whatever legs the strategy trades. On candles a stock's is its cash candle, and on a day whose `EQUITY` file has none of it `spot` is unknown and the day's events hold one `spot_unknown` saying why. It has no fields |
| `future("current"\|"mid"\|"far")` | contract | the future in that slot; `.ltp` `.bid` `.ask` `.oi` `.volume` |
| `option(ref, side)` | contract | `side` `"CE"` or `"PE"`; `ref` `"atm"`, `"atm+N"`, `"atm-N"` or `"strike:25000"` (rupees). A relative strike is re-resolved every second on the frame's own axis, and `+N` is *N* listed strikes **above** ATM whatever the side (OTM for a CE, ITM for a PE). Fields `.ltp` `.bid` `.ask` `.mid` `.oi` `.volume` `.iv` `.delta` |
| `straddle(ref)` | price series | a CE's plus a PE's LTP at one strike, unknown until both have traded that day (SPEC-33): `ref` as `option()`'s, or `"min"`, the strike whose CE + PE is cheapest among those with both priced and traded (a tie takes the lower). `straddle("atm")` is the replay's `atm_straddle` line |
| `straddle_vwap(ref)` | number series (paise) | the straddle's VWAP: each session minute from 09:15 weighs its last straddle price (CE + PE) by the smaller of the two legs' traded volume in it, from the session's start. `ref` is `"atm"`, the ATM strike at each second with one total carried across its changes (the replay's `atm_straddle_vwap` line), or `"strike:25000"`, one strike (the replay's `straddle_vwap` line); any other `ref` is refused. At each second it reads the minutes that have ended, never the one still forming, and is unknown until a minute carries volume, so the session's first minute never does. `straddle("atm") < straddle_vwap("atm")` is true while the ATM straddle trades below it |
| `atm_iv` | number series | the mean of the ATM CE's and PE's IV, a fraction: the replay's `atm_iv` line |
| `vix`, `vix("BANKNIFTY")` | number series | India VIX from NIFTY's chain file, or from the named index's chain file. The name is not checked at save: a misspelled index reads unknown for the whole run. On candles naming another index reads India VIX's own minute file instead (Q219) |
| `leg("id").premium`, `leg("id").pnl` | price series | an open leg's LTP, and its gross P&L, (LTP − fill) × quantity in your favour; unknown while the leg is not open |
| `combined_premium` | price series | the open legs' LTPs per unit, sold less bought; unknown with no leg open |
| `mtm` | price series | the strategy's MTM: the day's realised plus open gross P&L |
| `bar(s, "5m")` | bars | derived bars of `s`, timeframe `1m` `3m` `5m` `10m` `15m` `30m` `60m` `1d`; `s` is `spot`, a `future(…)`, an `option("strike:…", …)` (a relative strike has no one contract) or a `straddle(ref)` with any `ref` `straddle()` takes. Fields `.open` `.high` `.low` `.close` `.volume`. A bar holds the frames after its start up to and including its end (the 09:15 one-minute bar is 09:15:01 to 09:16:00) and is seen from its end. **A straddle's bars** are of the one series `straddle(ref)` reads each second, even while its strike moves, so a bar's close at its end second is `straddle(ref)` then. Where `straddle(ref)` is unknown at the end second (an `"atm+N"` off the frame's axis, a leg unpriced), the bar closes at the last known value in its window and is flagged gapped, as every derived bar does. A straddle has no volume of its own: its `.volume` is unknown, `vwap()` of it is refused (use `straddle_vwap`), and `candles()`, `pivot()`, `oi_change()`, `iv()` and `delta()` refuse a straddle |
| `candles(s, "5m")` | bars | broker candles: refused in a `per_second` run and, until C1's later part, in an `ohlc` run ([below](#in-an-ohlc-run)), so not usable today |
| `time` | time | the second's time of day |
| `dte` | number | the day's DTE, calendar days to expiry, or trading sessions to it when the strategy's `dte_basis` is `session` ([strategies.md](strategies.md)) |
| `weekday` | string | `"mon"` to `"sun"` |
| `param("name")` | the parameter's | a declared parameter ([sweeps.md](sweeps.md)): a number, a time, a duration or a string |

A contract with no field reads its LTP: `option("atm", "CE") > 150` compares the ATM call's LTP with ₹150. An option's, a future's or a stock's LTP is unknown until the contract first trades that day (its day volume 0, so the LTP is the previous close; SPEC-30, SPEC-33), and its bars hold only the seconds it traded. An index's spot has no volume and is never held back. A contract read by name is unknown on a day the archive lacks its source; the run goes on. **An index strategy of futures alone that reads an `option(…)`, `straddle(…)`, `straddle_vwap(…)`, `pcr(…)` or `iv_rank(…)`** needs that day's option chain: where the archive holds none, or its strike axis is untrusted and the run leaves those days out, the value is unknown, nothing enters on it and the day's events hold one `chain_unread` saying why.

## Indicators and functions

*n* counts samples on the input's own clock: `ema(spot, 20)` is 20 seconds, `ema(bar(spot, "5m").close, 20)` is 20 five-minute bars. **A length may be written as a duration** (SPEC-24), a literal or a duration `param()`, in `sma`, `ema`, `wma`, `rsi`, `stdev`, `macd` and `bollinger`, and counts the run's own samples: `ema(straddle("atm"), 89m)` is 5,340 seconds in a `per_second` run and 356 frames in an `ohlc` run ([below](#in-an-ohlc-run)), so one document reads alike in both. A plain number keeps its meaning, samples. Over a bar series a length counts bars, so a duration there is `E_INDICATOR_INPUT` ("a length over bars counts bars: write a number"). *s* is any series of prices or numbers, *b* a `bar(…)`, *w* a duration. State on seconds starts afresh each day; state on bars carries across days, and the run warms it up from earlier days. **An unknown input sample sets an indicator back:** `ema`, `rsi`, `macd` and the Wilder averages start their seeding again from nothing, and `sma`, `wma` and `bollinger` stay unknown until the gap has left their window. Either way the indicator is known again only after *n* fresh samples (*n* + 1 for `rsi`), so `ema(leg("x").premium, n)` warms up again each time the leg goes flat and re-enters. Every indicator returns a number (paise when its input is a price), except `lowest`, `highest`, `ago` and `first_known`, which keep their input's type, and `last_when`, `at_lowest` and `at_highest`, which keep the type of the value *x* they remember.

| Function | Returns | Known from |
| --- | --- | --- |
| `sma(s, n)`, `wma(s, n)` | the mean of the last *n* samples; weighted 1 (oldest) to *n* (newest) | the *n*-th sample |
| `stdev(s, n)` | the sample standard deviation of the last *n* samples, in the samples' own unit (paise for a price); *n* from 2 | the *n*-th sample |
| `ln(x)` | the natural logarithm of a number, or of a price in paise; unknown at 0 or below. Take it of a ratio, such as one close over another, and the unit cancels | when *x* is |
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
| `last_when(cond, x, w)` | *x* as it was at the latest sample in [*t* − *w*, *t*) at which `cond` was true; unknown when `cond` was not true in that window, or when *x* was unknown at that sample. `cond` is a condition, *x* a price or a number | a true `cond` in the window |
| `at_lowest(s, x, w)`, `at_highest(s, x, w)` | *x* as it was at the sample in [*t* − *w*, *t*) where *s* was lowest (highest), the latest on a tie; unknown when *s* has no known sample in the window, or when *x* was unknown at that one. *s* and *x* are prices or numbers | a known *s* in the window |
| `realised_vol(s, n, every)` | the sample SD of the last *n* log returns of *s* taken every `every`, annualised on session time; *n* from 2 | the (*n* + 1)-th sample |
| `iv(option(…))`, `delta(option(…))` | the option's Black-76 IV (a fraction) and delta | when IV is defined |
| `iv_rank(n_days)` | 100 × (ATM IV now − min) / (max − min), min and max over the previous *n_days* days' closing ATM IV | *n_days* earlier days with a known ATM IV |
| `oi_change(contract, since)` | OI now less OI at `since`: `"day_open"` or a duration ago; an option or a future | both known |
| `pcr(field, scope, n)` | puts ÷ calls of `"oi"` or `"volume"` over `"all"` strikes or `"atm_n"` (ATM and *n* each side); with `"all"` write any whole *n* | at once |
| `spike(series, w, days, settle)` | `.up`, `.down`: the spike score, below | the session's open + `settle`, with `days` earlier sessions |
| `first_known(a, b, …)` | the first of its 2 to 8 arguments known at the second, all prices or all numbers; unknown when none is. A number literal beside a price argument is rupees, as in a sum, so `first_known(spot, 24987.35)` falls back to ₹24,987.35. A constant argument makes it always known, and beside numbers a constant is raw paise: `first_known(ema(spot, 300), 100)` falls back to ₹1.00. A price cannot sit beside its own average, which is a number, so `first_known(spot, ema(spot, 300))` is refused. It runs on its arguments' clocks together, so a bar argument gives its last closed bar; it keeps no state of its own, and on bars the warm-up is its longest argument's | when any argument is |

Every length is a whole number from 1 to 1,000,000; every duration argument is above 0.

**Memory.** `last_when`, `at_lowest` and `at_highest` run on their arguments' clocks joined, as arithmetic joins them, and a sample is a second of that clock: on one bar feed a bar's close, beside a second read every second, and on two bar feeds a second at which one of the bars closes. As with `lowest`, the current sample is never in the window, so `last_when(spot > 25000, spot, 10m)` is the spot at the latest earlier second within 10 minutes at which it stood above ₹25,000. "First X, then within 10 minutes Y" is `Y and last_when(X, 1, 10m) > 0`.

## The spike score

`spike(series, w, days, settle)` asks: how far has `series` risen (`.up`) or fallen (`.down`) within the last `w`, measured against how much it usually moves at this time of day, scaled to how busy today has been?

| Argument | Means |
| --- | --- |
| `series` | `"spot"`, `"atm_straddle"` (`straddle("atm")`), `"min_straddle"` (`straddle("min")`) or `"atm_iv"` |
| `w` | the window the rise is measured over, a duration (`15m`) |
| `days` | how many earlier sessions the time-of-day profile is learned from, a whole number (`20`) |
| `settle` | how long after the session's open (from the session calendar, 09:15 on a usual day) the score stays unknown, a duration above 0 (`5m`) |

How it is worked out:

1. **Minutes.** Each session minute from 09:15 takes the series' last known value in it, *x*ₘ. A minute's move is \|ln(*x*ₘ / *x*ₘ₋₁)\|.
2. **The profile *s*(*m*):** the usual size of a move at minute *m*, the mean move over the `days` most recent earlier sessions in the per-minute market table that are complete for the series: a known move at every minute they share with today's session. A shorter session, such as one from before the close moved later, counts over its own minutes, and the mean at a minute is taken only where every one of those sessions has a move. Its log is smoothed by a least-squares fit of a constant and three sine and cosine pairs over the day, so the curve keeps the open's busy start and the quiet middle without each day's noise.
3. **Today's level *L*:** today's completed moves summed, over the profile summed across the same minutes. *L* = 1.4 means today has moved 40% more than usual so far.
4. **The score:** `.up` = ln(*x*ₜ / `lowest`(*x*, *w*)) ÷ (*L* × √Σ *s*(*m*)²), the sum over the minutes whose start lies in [*t* − *w*, *t*). `.down` uses ln(`highest`(*x*, *w*) / *x*ₜ). The denominator is how far a series moving at today's pace would usually wander over that window, so `.up >= 3` reads "a rise from the window's low three times that".

It is unknown before the session's open + `settle`, with fewer than `days` complete earlier sessions in the table, with fewer than 7 minutes to fit, or before today has a completed move; on a stock it is `E_INDICATOR_INPUT`. A minute is read only after it has ended. **Read k as a scale, not a probability:** *s*(*m*) is a mean absolute move rather than a standard deviation, and the rise is measured from the window's lowest point, so the score is positive whenever the series is off its low and has no normal tail. Find a threshold on data: sweep it, and compare its entries with entries made at random times ([sweeps.md](sweeps.md#using-sweeps-well)).

## In an OHLC run

A run in the `ohlc` data mode (C1; [simulator](../engine/next/simulator.md) §2, "An OHLC run"), and so each trial of a sweep, each window of a walk-forward and a hold-out's spend on candles (E1 T1), reads FYERS' 1-minute candles, each walked as four frames: the open at 15 s past the minute's start, the two extremes at 30 and 45 s, and the close at the next minute's start, the second it becomes visible. A run at `3m` to `60m` (E1 T2) reads that timeframe's candles the same way, its four frames a quarter of the bar apart: 75 s each at `5m`. A day the 1-minute candles hold has its bars built from them, whatever that timeframe's folder holds, and only a day with no 1-minute file is read from the timeframe's own file (BAR-8), each bar from 09:15 its minutes' first open, highest high, lowest low, last close and summed volume, flagged partial where a minute is missing; the day's last bar is short where the close cuts it (15:15 to 15:30 at `60m`), its four frames a quarter of its own length apart. Every 15 s below is the frame's length at `1m`; at another timeframe read the frame's own, so at `5m` `ema(x, 90m)` is 72 frames and `ema(x, 89m)` is refused, "a length of 5340 s is not a whole number of an ohlc run's 75 s frames". At a timeframe other than `1m` `spike()` and `vwap`, `straddle_vwap` are refused, since they count and weigh one-minute candles. The extremes come in the order the run's `path` names, none of them reading the minute's close: `low_first` or `high_first` fixes the spot's order every minute and every option follows the spot by its side, so at the spot's high frame a call reads its high and a put its low; under `adverse` a lone leg of the strategy meets its own worse extreme first, a sold leg its high and a bought leg its low, and two or more legs held or entering together meet the minute in one spot order, the one worse for them as a whole, so a spread is never read with its sold leg at its high beside its bought leg at its low (SIM-38), while the spot and the chain an expression reads walk low first. Expressions read those frames as they read seconds:

- **Every series samples every frame,** four times a minute: `spot`, `straddle(…)`, an option's `.ltp`, `leg().premium`, `mtm`, `vix` (India VIX walks its own candle: the chain file's for an index strategy that names no other index, else India VIX's own `1MIN/INDEX/NSE/INDIAVIX/` minute file, for a `vix("BANKNIFTY")` or a filter's `origin` naming another index and for every stock strategy, with an option leg or without, Q187, Q219; unknown on a day without that file, and at a minute that file lacks, never the minute before's value, Q231). `time` is the frame's time, so `time >= 10:00:00` is first true at the 09:59 candle's close.
- **Lengths count frames,** and state on frames starts afresh each day. `ema(straddle("atm"), 356)` is 356 frames, 89 minutes. **A length written as a duration is turned into frames** (SPEC-24): `ema(straddle("atm"), 89m)` is the same 356 frames, and 5,340 seconds in a `per_second` run. One that is not a whole number of 15 s frames is refused, naming it: `ema(x, 20s)` is "a length of 20 s is not a whole number of an ohlc run's 15 s frames".
- **A duration is a window of seconds.** `ago(spot, 15m)` is the frame 15 minutes back, and a 15 s window holds one frame, the one before: `last_when(c, 1, 15s)` is whether `c` held at the previous frame, as `x[1]` is the previous frame's value. **A window under 15 s reads as the previous frame** (SPEC-24): in `lowest`, `highest`, `ago`, `last_when`, `at_lowest` and `at_highest` it is read as 15 s, so `ago(x, 1s)` and `last_when(c, 1, 1s)` mean on candles what they mean per second, the sample before. A window of 15 s or more must be a whole multiple of 15 s, and so must every other duration, `spike()`'s window and settle and `realised_vol()`'s spacing included; any other is refused.
- **`atm_iv` takes the run's `iv`.** Under `black76` (Black-76 on the closes) or `fyers` (FYERS' own IV) it is known at close frames only. At the open and extreme frames it is unknown, and so is anything worked from it, `spike("atm_iv", …)` included. So `lowest`, `highest` and `last_when` over it see the closes alone, while `atm_iv[1]` or `ago(atm_iv, 15s)` at a close reads the unknown frame before it: write `ago(atm_iv, 1m)` for the previous close. **Under `black76_frames`** it is Black-76 at every frame, from that frame's own prices and its spot's ATM strike, so `highest(atm_iv, 10m)`, `lowest` and spike's window low see the minute's extremes as well as its close; at a close it is `black76`'s value and spike's minute rows are still the closes.
- **Entry and exit conditions are judged at every frame** (C1 task 19, the gap study's M3), the rising edge measured from the previous frame. **Under `black76` or `fyers`,** whose `atm_iv` is known at closes only, an entry is still judged at close frames only, its edge from the last close, so such a run keeps its results. **A condition takes effect where it became true between the frame before and its own frame** (SIM-19, C1 task 22): each side of a comparison is a straight line between the two frames, and a comparison that changed turns where its two lines met; `and` takes effect at the last such point, `or` at the first, and `not` over one comparison turns it the other way, while a comparison that did not change keeps its truth. So `straddle("atm") > 150`, `spot < ago(spot, 15m)` and `atm_iv <= 0.98 * highest(atm_iv, 10m)` each take effect where their two lines met, and `a > b and c > d` where the later of the two did. An exit fills there, and so does an entry, every leg at that point's price between its two frames and the ATM strike taken from the spot there. The condition takes effect at its frame instead, an exit filling at the frame's price and an entry at the next frame's, when a comparison that changed has no line (`==`, `!=`, or neither side a series, as `dte` and `time`), a leaf is no comparison (`spot > 25000 and true`), a `not` covers more than one comparison, a value is unknown at either frame (so, under `black76` or `fyers`, a condition reading `atm_iv` at a close), or the frame is a minute's open, since nothing trades between a close and the next open. A leg's stop, target or trail fills at its level, unless the minute's open went through it, which fills at the open. The trade list names such a fill "between 1st extreme and 2nd extreme (0.60)".
- **`straddle_vwap()` is worked from the minute candles** (SPEC-25), with the formula the replay's candle VWAP uses (ANA-38): each minute's price is its CE and PE closes together, at the strike the reference names (for `"atm"`, the strike nearest that minute's spot close), and its weight the smaller of the two legs' traded volume in that minute; the VWAP is Σ price × weight / Σ weight over the minutes closed so far, unknown until a minute weighs something, and a minute with no price or no weight leaves it as it was. **The first minute with a price weighs nothing** (SPEC-36), as in a per-second run, where no reading comes before it: on a day that trades from 09:15 that is the 09:15 candle, so the VWAP is first known at 09:17:00, from the 09:16 candle, and a contract that first trades later gives that first minute no weight; every later minute weighs its own candle's volume. **A minute's VWAP is seen from its closing frame** (s + 60), and the s + 15, s + 30 and s + 45 frames read the minute before (rule 6). `vwap(bar(option(…), "1m"))` is the option's own close weighed by its own volume the same way (SPEC-26), and on a stock `vwap(bar(spot, "1m"))` is its equity's close weighed by the equity's own minute volume, from the day's `EQUITY` file whether or not the strategy trades an equity leg, an option leg's chain spot included (Q187, Q218); on a day whose `EQUITY` file does not hold the stock it is unknown, and the day's events hold one `volume_unknown` naming the file. A run that reads a VWAP lists "VWAP worked from minute candles: each minute's close weighed by its traded volume, the first minute with a price by none, seen from its closing frame" in its basis; a run made before SPEC-36 keeps the label it was made with, which names no first minute, and its first minute weighed.
- **`bar()` on candles** (SPEC-26) is allowed when its timeframe is a whole number of the run's bars: `bar(spot, "5m")` in a `1m` or `5m` run, `bar(spot, "15m")` in a `5m` run. Its bars are built from the run's candles by BAR-8's rule, from 09:15, each its candles' first open, highest high, lowest low and last close, and **a bar is seen from its closing frame**: the 09:15 `5m` bar from 09:20:00 in a `1m` run. A bar that a missing minute or an untraded candle leaves short of prices counts the seconds it lacks as gapped, and the day's last bar is flagged partial where the close cuts it. Its state is not warmed from the days before the run nor from the per-second archive (Q182), and carries from one candle day of the run to the next. Its `.volume` reads the minute volumes the candles hold (Q182, as `vwap` does): an option's bar sums its candles' traded volume, a candle with no trade counting 0 and one without a volume making the bar's unknown, and a stock's spot bar sums its equity's minute volume the same way, with an option leg too (Q187, Q218); an index's spot and a straddle have no volume, so theirs is unknown, as per second. A timeframe that is not a whole number of the run's bars is refused, "bar(…, "3m") is not a whole number of an ohlc run's 5m bars, from which it is built", and so is `"1d"` of anything but an index's `spot` (below). A `check_on` on a candle's close is still refused.
- **`bar(spot, "1d")` on candles holds the earlier sessions** (SPEC-43), on an index and at every `bar_timeframe`: `[0]` is the session before the day, `[1]` the one before that. Each is built from that day's own 1-minute spot candles from 09:15: the first open, the highest high, the lowest low and the last close. A bar that comes out with a price of 0 is unknown, as a session with no file is (ENG-25).
  - **Which days are sessions** comes from the exchange's holiday table: a weekday it does not list, or a weekend day it lists as a full session. A Muhurat or a drill session is no daily bar. A day the candles hold and the table does not count is named in the run's labels, so a full weekend session not yet entered in Admin → Holidays shows itself.
  - **A session whose spot file is missing or unreadable** is never stepped over. The days whose lookback reaches it read unknown, and each such day's `warm_up_short` event names the file's date and why.
  - **Every day is seeded afresh** with as many sessions as the expression needs, so its answer does not depend on where the run starts.
  - A per-second run keeps its own rule: its daily bars are the archive's earlier days.
- **`spike()`** learns its profile from minute rows worked out from the candle files, each minute's close, and today's minute is its close. **A candle day's minutes are the ones its spot candles cover,** from 09:15 to the day's last spot candle. FYERS' spot ends at 15:29 although its chain runs to 15:39 from 2026-08-03, so a session missing only the minutes after its spot's last candle counts as complete for the profile, and one missing a minute before it does not. Nothing is carried past that candle: `spike("atm_iv", …)` on such a day is known from the open + `settle` to the 15:29 candle's close at 15:30:00 and unknown after it, as are `"spot"` and `"atm_straddle"`; `"min_straddle"`, which needs no spot, reads on to the close against the fitted profile.

**Refused at run creation** (`E_SERIES_FOR_MODE`, with the reason), beside a `bar()` that is not a whole number of the run's bars and a `candle_close` above, and what the document itself may not ask on candles ([simulator](../engine/next/simulator.md) §2):

| Refused | Why |
| --- | --- |
| `.bid`, `.ask`, `.mid` | a candle holds no quote |
| `iv()`, `delta()`, `.iv`, `.delta` | on candles an expression reads no option IV or Greek but `atm_iv`; a delta strike rule and a leg's delta stop or target do read delta, at each candle's close (SPEC-38): Black-76 from the close by default, or FYERS' own with ours in its gaps under `candles.delta` `fyers` (SRC-20) |
| `iv_rank()` | it is built from the archive's daily table |
| `.oi`, a contract's `.volume`, `pcr()`, `oi_change()` | an `ohlc` run opens no OI or volume (a bar's `.volume` is read, above) |
| `bar(…, "1d")` of anything but an index's `spot`, and any `bar(…, "1d")` in a hybrid run | a daily bar on candles is an index's spot alone, from one source (SPEC-43); a hybrid run answers `422 unconfigured` |
| `pivot()` | an earlier day's value on candles is not built; the run fails with this reason |
| `future()`, `candles()` | not read by C1's first part, which reads an index's chain and spot alone |
| a duration that is not a whole multiple of 15 s, but a window under 15 s, which reads as the previous frame | no frame falls inside 15 s |
| a length written as a duration that is not a whole number of 15 s frames | a length counts frames |

## Parameters inside an expression

`param("name")` folds to the trial's value when the expression is compiled, so a sweep reaches inside an expression ([sweeps.md](sweeps.md)). A parameter whose value is a JSON number is a number; a string `"HH:MM:SS"` is a time; a string such as `"15m"` is a duration; any other string is a string.

| Argument | May be `param("…")` | Example |
| --- | --- | --- |
| a threshold or factor in a comparison or arithmetic | yes, a number (rupees beside a price) | `rsi(bar(spot, "5m").close, 14) > param("level")` |
| a length: `sma` `ema` `wma` `rsi` `stdev` `atr` `adx` `donchian` *n*, `macd`'s three, `bollinger` *n*, `supertrend` *n*, `stoch`'s three, `realised_vol` *n*, `iv_rank` *n_days*, `spike` `days`, `pcr` *n* | yes, a whole number | `ema(bar(future("current"), "5m").close, param("fast"))` |
| `bollinger` *k*, `supertrend` *m* | yes, a number above 0 | |
| a duration: `lowest` `highest` `ago` `last_when` `at_lowest` `at_highest` *w*, `realised_vol` `every`, `spike` `w` and `settle`, `oi_change` `since` | yes, `"15m"` | `lowest(combined_premium, param("w"))` with `"w": {"value": "30m", …}` |
| a time: `opening_range` `start` and `end`, `time > …` | yes, `"09:30:00"` | |
| a string argument (`option()`'s ref and side, `straddle()`'s ref, `spike`'s series, `pivot`'s kind, `pcr`'s field and scope, `leg()`'s id, `future()`'s slot) | yes, a string | `option("atm", param("side"))` with `"side": {"value": "CE", …}` |
| `x[n]` | no: *n* is written out | |
| `bar()` and `candles()` timeframes | only `"1d"`: a minute timeframe such as `"5m"` is read as a duration, which the timeframe refuses, while `"1d"` is not a duration and stays a string | |

Every swept value is checked against every expression that reads it when the strategy is saved: a value an expression refuses is `E_PARAM_TYPE` at `/parameters/<name>/sweep`. An undeclared name inside an expression is `E_EXPR_TYPE` ("no parameter is named …").

## On the replay's charts

Every comparison and crossing in an entry or exit condition is drawn on the replay's charts as its two sides. A side goes on the chart whose units it has: a read of `spot`, `vix`, `straddle("atm")`, `straddle("strike:X")`, `straddle_vwap(…)` of those, `option("strike:X", side)` and its `.iv`, `atm_iv`, `future(slot)`, `leg("id").premium` or `mtm`, and anything built from one by a constant factor or offset, a sum or difference within one chart, or an indicator in its input's units (`sma`, `ema`, `wma`, `vwap`, `lowest`, `highest`, `ago`, `x[n]`, the bands of `bollinger`, `donchian`, `supertrend`'s line, `opening_range`, `pivot`, a bar's open, high, low and close, a straddle bar's on its straddle's chart). `last_when`, `at_lowest` and `at_highest` go on the chart of the value *x* they remember, so `spot > last_when(…, spot, 30m)` is drawn on the spot chart. A constant is a level. A comparison with no such chart (`rsi(spot, 14) < 30`) gets a chart of its own, and one of times, text or booleans is not drawn. So the exit condition `spot crosses_below ema(spot, 900)` is one line, "trailing line ema(spot, 900)", on the spot chart. A line is in its colour where it is in force (it alone could make the condition true then, and the condition counts: an exit while a leg is open) and muted elsewhere, so in `A or (mtm >= param("lock") and B)` the line of `B` is in force only once the MTM reaches the lock. The second a condition fired is a circle on its line. A `first_known(…)` ladder of averages draws each of its arguments as a muted rung from the second it is known, labelled by its length ("15 min" for `ema(spot, 900)`), and the trailing line in the colour of the rung it reads. Each line is off until it is ticked under Strategy lines in its chart's **Indicators** menu, where it is named by its condition first ("Exit 1: trailing line 1.02 * first_known(…)", "Entry, side 1: …"); once a side of `per_side` books has exit conditions of its own, those read "Side 1 exit" and every side's entry "Side 2 entry", while the strategy's own exits stay "Exit 1". A ladder's rungs are one checkbox ("Fibonacci rungs (8 to 89 min)"), and stay one when several lines on the chart read the same ladder text, such as a side's exit and another side's entry, its title naming each line; a line left off draws nothing, not even the circle. A comparison's own chart draws its lines without one.

## Errors

Each message gives the character offset, counted from 0, and what was expected.

| Code | Examples |
| --- | --- |
| `E_EXPR_PARSE` | `expected ')'`, `expected a value`, a time such as `25:00:00`, an unclosed string, more than 1,024 tokens |
| `E_EXPR_TYPE` | `nothing is named foo`; `sma takes 2 argument(s)`; `no parameter is named k`; `no leg has the id x`; `a bar series needs .open .high .low .close or .volume`; `bars need one contract: a relative strike moves every second`; `24987.355 is not rupees of at most 2 decimal places`; `these numbers do not come to rupees of at most 2 decimal places` (`spot > 100 / 3`); `these two values cannot be compared`; `first_known takes 2 to 8 arguments`; `first_known takes all prices or all numbers`; `last_when keeps a price or a number`; `at_lowest compares prices or numbers`; `expected a duration`; `a straddle is two contracts: expected spot, future(…) or option(…)`; `a broker has no candles of a straddle: use bar(straddle(…), …)`; `a condition is true or false` (an entry or exit that is a number); `a level's expression is a number of paise` (an `expr_at_entry` that is a condition) |
| `E_INDICATOR_INPUT` | `expected a whole length from 1 to 1000000`; `a length over bars counts bars: write a number` (a duration as a length over a bar series); `expected a positive duration`; `an index has no volume` (`vwap` on an index's spot); `atr reads a bar series`; `a straddle has no volume of its own: use straddle_vwap(…)`; `last_when reads a series` (every argument a constant or a scalar); `spike reads an index's per-minute market table` (a stock); `macd's fast length is below its slow one`; `a sample deviation needs 2 returns` |
| `E_STOCK_OPTION` | `it reads an option chain (an option, a straddle, their IV or a put-call ratio), which a stock strategy (M&M) with no option leg does not open`: a stock's futures and shares are read without its options, so such a price would never be known |
| `E_SERIES_FOR_MODE` | at run creation: a `bar()` whose timeframe is not a whole number of an `ohlc` run's bars, or a `candle_close`, in an `ohlc` run, `candles()` in any run, and what an `ohlc` run cannot back ([In an OHLC run](#in-an-ohlc-run)), each with its reason |

## Worked examples

Each example below is part of a whole strategy on NIFTY, intraday, one lot a leg, with a session of 09:15 to 15:30. The fragments show the keys that make each one what it is; [strategies.md](strategies.md#a-whole-document) shows every key of a whole document.

**A. A short straddle that leaves when the premium jumps.** Sell the ATM call and put at 09:20, with no stops, and get out when their combined premium has risen 30% above its lowest of the last 30 minutes:

```json
"timing": { "entry": { "at": "09:20:00" }, "exit_time": "15:15:00", "no_reentry_after": null },
"entry": { "type": "at_time" },
"exit_conditions": [ { "expr": "combined_premium >= 1.3 * lowest(combined_premium, 30m)", "exit": "all" } ]
```

- `combined_premium` is a price: the open legs' LTPs per unit, sold less bought. `1.3 * lowest(…)` is multiplied, so it is a number in paise, and a price compares with a number directly.
- `lowest(…, 30m)` reads the samples before this second, never this one, so the premium is measured against a low it has already made.
- The exit condition is a level: it exits at the first second it is true while a leg is open. Anything left open goes at 15:15.

**B. A 5-minute EMA crossover on the current future, with an ATR stop.** Buy the current future when the fast EMA of its 5-minute closes crosses above the slow one, between 09:45 and 14:45. Get out when it crosses back, or at a stop two ATRs below the entry:

```json
"parameters": {
  "fast": { "value": 9, "sweep": { "values": [5, 9, 13] } },
  "slow": { "value": 21, "sweep": { "values": [21, 34] } },
  "atr_mult": { "value": 2, "sweep": { "values": [1.5, 2, 3] } }
},
"timing": { "entry": { "between": ["09:45:00", "14:45:00"] }, "exit_time": "15:15:00", "no_reentry_after": null },
"legs": [
  { "id": "fut_long", "instrument": { "type": "future", "slot": "current" }, "action": "buy", "lots": 1, "strike": null,
    "risk": { "stop_loss": { "type": "expr_at_entry", "as": "points",
                             "expr": "param(\"atr_mult\") * atr(bar(future(\"current\"), \"5m\"), 14)" },
              "target": null, "trailing": null, "timed_trailing": null, "lock_and_trail": null,
              "check_on": { "type": "ltp" } },
    "reentry": null, "momentum": null, "on_stop_loss": { "open_lazy": [] }, "on_target": { "open_lazy": [] } }
],
"entry": { "type": "condition", "max_entries": 3,
  "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_above ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))" },
"exit_conditions": [ { "exit": "all",
  "expr": "ema(bar(future(\"current\"), \"5m\").close, param(\"fast\")) crosses_below ema(bar(future(\"current\"), \"5m\").close, param(\"slow\"))" } ]
```

- Both sides of each crossing are bar series, so a crossing can only happen at a bar's close. State on bars carries across days, so the run warms the averages up from earlier days.
- `atr` is in paise, so the stop's distance is paise per unit, fixed at the entry decision. With an ATR of ₹20 and `atr_mult` 2, the stop sits ₹40 below the entry fill.
- `max_entries` is 3: after an exit, the next cross above may enter again, up to three times a day.
- A future leg needs `"strike": null`, and the document saves with the warning `W_FUTURES_FROM`.
- A grid sweep of the three parameters runs 3 × 2 × 3 = 18 trials ([sweeps.md](sweeps.md)).

**C. An opening-range breakout with an IV condition.** Buy the ATM call when the spot breaks the first quarter hour's high while ATM IV is under 15%, between 09:30 and 14:30. Get out if the spot falls back through the range's low:

```json
"timing": { "entry": { "between": ["09:30:00", "14:30:00"] }, "exit_time": "15:15:00", "no_reentry_after": null },
"entry": { "type": "condition", "max_entries": 1,
  "expr": "spot crosses_above opening_range(spot, 09:15:00, 09:30:00).high and atm_iv < 0.15" },
"exit_conditions": [ { "expr": "spot < opening_range(spot, 09:15:00, 09:30:00).low", "exit": "all" } ]
```

- The range is known from 09:30:00, the first second at or after its end, so no crossing can come before it.
- `crosses_above` is an event and `atm_iv < 0.15` a level, so the condition is true only at the second of the crossing, and only if IV is below 15% then. `atm_iv` is a fraction: 0.15 is 15%.
- The `range_breakout` entry does the first half from menus; the expression form lets it carry other conditions.

**D. An RSI condition with a VWAP filter.** Buy the ATM call, with a 30% stop, when the current future's 14-bar RSI on 5-minute bars crosses above 50 while that bar closed above the future's VWAP. Get out when the RSI falls below 40:

```json
"timing": { "entry": { "between": ["09:45:00", "14:30:00"] }, "exit_time": "15:15:00", "no_reentry_after": null },
"entry": { "type": "condition", "max_entries": 2,
  "expr": "rsi(bar(future(\"current\"), \"5m\").close, 14) crosses_above 50 and bar(future(\"current\"), \"5m\").close > vwap(bar(future(\"current\"), \"5m\"))" },
"exit_conditions": [ { "expr": "rsi(bar(future(\"current\"), \"5m\").close, 14) < 40", "exit": "all" } ]
```

- The RSI is a plain number from 0 to 100, so 50 and 40 are numbers, not rupees.
- The bar's close is a price and `vwap(…)` a number in paise, so they compare directly.
- `vwap` reads the future because an index's spot has no volume. A strategy may read one instrument and trade another.
- Every part reads the same 5-minute bars, so the condition changes only when a bar closes.

**E. A trailing exit on a ladder of averages.** Example C's call trails the spot's averages: it exits when the spot crosses below the longest of a 30, 15 and 5-minute EMA that is known at that second. It keeps C's range-low exit beside it, and either exits every open leg:

```json
"exit_conditions": [
  { "expr": "spot < opening_range(spot, 09:15:00, 09:30:00).low", "exit": "all" },
  { "expr": "spot crosses_below first_known(ema(spot, 1800), ema(spot, 900), ema(spot, 300))", "exit": "all" }
]
```

An EMA on seconds starts afresh each day and is known at its *n*-th sample. With the spot known every second from 09:15, the three lines appear at about these times:

| Line | Samples | Known from about |
| --- | --- | --- |
| 5 minutes | 300 | 09:20 |
| 15 minutes | 900 | 09:30 |
| 30 minutes | 1,800 | 09:45 |

- **Longest first.** `first_known` takes the first argument that is known, so the lines are listed longest first. The trail follows the 5-minute line from 09:20, the 15-minute from 09:30 and the 30-minute from 09:45 for the rest of the day. A single 30-minute line would give no trailing exit before 09:45.
- **The step can fire the exit.** When a longer line appears, the trailing line jumps to it at that second, so a crossing can come from the jump rather than from the spot. After a rise, the longer, slower line sits lower, so the jump moves the line away from the spot and cannot fire the exit. After a fall, the longer line sits higher: a spot just above the shorter line can be below the longer one, and `crosses_below` fires at the step though the spot stood still. So an exit at about 09:30 or 09:45 may be the step's.
- **A gap starts the climb again.** An unknown spot second sets every line back (the indicators' rule above), so the ladder is unknown for the next 5 minutes, then trails the 5-minute line and climbs as each longer line returns. A longer line that is reset while a shorter one is known hands the trail to the shorter one at that second.
- **Parameters** work as elsewhere: each length takes one literal or `param()` on its own, and a factor in front can be a `param()` (`param("f") * first_known(…)`).
- **On the replay's charts** the ladder is one trailing line on the spot chart, with each rung drawn muted from the second it is known, each ticked in the chart's Indicators menu.

The same form trails an option: with `leg("ce_long").premium` in place of `spot`, each EMA starts when the leg enters, since the premium is unknown while the leg is flat.

**F. The straddle-jump rule: a call or a put credit after the ATM straddle jumps.** Within the last 30 one-minute candles the ATM straddle closed 5% or more above its low and above its VWAP; at the first close below the VWAP after that, sell a call credit spread when the spot rose from the straddle's low candle to the jump candle, and a put credit spread when it fell. The language has no variables, so the rule is written out in full; with these names for its parts:

```text
C    = bar(straddle("atm"), "1m").close
V    = straddle_vwap("atm")
P    = bar(spot, "1m").close
JUMP = C > V and C >= param("jump") * lowest(C, param("window"))
MOVE = last_when(JUMP, P - at_lowest(C, P, param("window")), param("window"))
```

the call side is `C < V and MOVE > 0` and the put side `C < V and MOVE < 0`:

```json
"parameters": {
  "jump": { "value": 1.05, "sweep": null },
  "window": { "value": "30m", "sweep": null }
},
"timing": { "entry": { "between": ["09:20:00", "14:30:00"] }, "exit_time": "15:15:00", "no_reentry_after": null },
"entry": { "type": "condition_sides", "max_entries": 1, "sides": [
  { "open": ["ce_short", "ce_hedge"],
    "expr": "bar(straddle(\"atm\"), \"1m\").close < straddle_vwap(\"atm\") and last_when(bar(straddle(\"atm\"), \"1m\").close > straddle_vwap(\"atm\") and bar(straddle(\"atm\"), \"1m\").close >= param(\"jump\") * lowest(bar(straddle(\"atm\"), \"1m\").close, param(\"window\")), bar(spot, \"1m\").close - at_lowest(bar(straddle(\"atm\"), \"1m\").close, bar(spot, \"1m\").close, param(\"window\")), param(\"window\")) > 0" },
  { "open": ["pe_short", "pe_hedge"],
    "expr": "the call side's text, ending in < 0 in place of > 0" }
] }
```

The legs are `ce_short` (sell the ATM call), `ce_hedge` (buy the call 4 strikes above), `pe_short` (sell the ATM put) and `pe_hedge` (buy the put 4 strikes below).

- **The jump.** `JUMP` holds at a second when the straddle's last closed candle is above its VWAP and at least `jump` times the lowest close of the candles before it within `window`. `lowest` leaves out the current candle, so it is known from 09:17:00, the second candle's close, with or without an earlier day held.
- **The side.** `MOVE` is `P - at_lowest(C, P, window)` as it stood at the latest second within `window` at which `JUMP` held: the spot's one-minute close at the jump candle less its close at the low candle, the candle with the lowest straddle close in the window before it (the latest on a tie). Above 0 the spot rose, so the call side; below 0 it fell, so the put side; with no jump in the window it is unknown, and no side enters.
- **The entry.** A side enters on its own rising edge, so at the candle close that first takes the straddle below its VWAP after a jump; `max_entries` 1 takes one side a day.
- **Clocks.** `C` and `P` are bars of two feeds, so `at_lowest(C, P, …)` takes a sample only when a candle closes; `V` is read every second, so `JUMP` and `C < V` are judged every second against the last closed candle.
- **A worked day** (`tests/fixtures/examples/jump`, 2026-11-11): the straddle falls to its low, ₹190.00, at the candle closing 09:30:00, with the spot at 24,980.00, drifts up to ₹194.20, and the candle closing 09:45:00 jumps to ₹205.00, above 1.05 × ₹190.00 = ₹199.50 and above the VWAP, with the spot at 25,040.00. The candle closing 09:46:00 closes at ₹192.50, below the VWAP. `MOVE` is 25,040.00 − 24,980.00 = +₹60.00, so the call side enters at 09:46:00: it sells the 25,050 call and buys the 25,250 call, filled at the next touch, 09:46:01. On 2026-11-12 the spot falls from 25,020.00 at the low candle to 24,960.00 at the jump candle, `MOVE` is −₹60.00, and the put side enters at the same second.

### The previous day's range against its volatility

Sell only after a wide day, wide being judged against the last five days' volatility, and only once the spot has left the day's low. It runs per second and on candles alike:

```
time >= 09:43:00
and 1000 * (spot - lowest(spot, 28m)) >= lowest(spot, 28m)
and 100 * (bar(spot, "1d").high - bar(spot, "1d").low) / bar(spot, "1d").close
    >= 0.02 + 0.088 * 1587.4508 * stdev(ln(bar(spot, "1d").close / bar(spot, "1d").close[1]), 5)
```

- **The range** is the session before's high less its low, as a percentage of its close.
- **The volatility** is the sample deviation of five daily log returns, so it needs six earlier closes. 1587.4508 is 100 × √252: a percentage a year of 252 sessions. Write the scale you mean, since `stdev` applies none.
- **It needs a term read every second,** here `spot`. A condition made of daily bars and `time` alone is judged only when a daily bar closes, so it never holds at 09:43.

## What the language cannot express today

- **No exit a fixed time after entry.** No variable says when a leg entered or how long it has been held; `exit_time` and `time` are clock times, and `timed_trailing.start_after` only delays a trail. A partial substitute: `ago(leg("ce_short").premium, 30m) > 0` is true when that leg was open 30 minutes ago, so as an exit condition it closes about 30 minutes after the entry. Check it on a replay before relying on it, and mind two cautions: a re-entry made within 30 minutes of an exit is exited at once, because the old leg was open 30 minutes earlier; and second-clock state restarts each day, so on a BTST or positional hold it fires 30 minutes into every session.
- **No value captured at entry.** Nothing remembers, say, ATM IV or the spot at the entry second, so "exit when IV has fallen 10% from its entry value" cannot be written. What is fixed at entry is the leg's own fill (which `pct` and `points` stops, `leg().pnl` and re-entry at cost measure from) and an `expr_at_entry` distance. "Exit when the short premium halves" is a `pct` target of 50.
- **Memory only within a window.** `last_when` remembers a value at the latest earlier second a condition held, and `at_lowest` and `at_highest` a value where a series was lowest or highest, each within a window, so "first X, then within N minutes Y" is `Y and last_when(X, 1, Nm) > 0`, and example F carries the spot's move from a jump to the first close below the VWAP. What still cannot be written: a value at the *first* second a condition held (only the latest is kept), a count of how often something happened, a latch that stays set past its window, and memory on the second's clock across days (it starts afresh each day).
- **No exit of one leg** from an expression: `exit` is only `"all"`. A single leg leaves through its own stop, target or trail.
- **No bar that has not closed,** no broker candles, and no `x[n]` with *n* from a parameter.
- **No user variables, functions, loops or comments,** and no stock options in a per-second run (they run on candles), second expiry, rolling adjustments, portfolios or code of your own.

# Parameters, sweeps and telling a real edge from a lucky one

A sweep runs one strategy many times, each time with different values of its declared parameters, and ranks the runs by a metric you choose. That makes it a search, and a search always finds something that looks good. This page says how to declare parameters, how to run sweeps, walk-forwards and a hold-out, and how to read the figures that say how much of the best result is luck.

## Parameters

A parameter is a named value in the document's `parameters` object ([strategies.md](strategies.md)), used in place of a field's value with `{"param": "name"}`, or inside an expression with `param("name")` ([expressions.md](expressions.md)). Here the short straddle of [expressions.md](expressions.md#worked-examples), example A, takes its stop, entry time, strike, jump and window from five parameters:

```json
"parameters": {
  "sl_pct":     { "value": 25,         "sweep": { "from": 15, "to": 40, "step": 5 } },
  "entry_time": { "value": "09:20:00", "sweep": { "values": ["09:20:00", "09:30:00", "09:45:00"] } },
  "w":          { "value": "30m",      "sweep": { "values": ["15m", "30m", "45m", "60m"] } },
  "strike":     { "value": "ATM",      "sweep": { "values": ["ATM", "OTM1", "OTM2"] } },
  "jump":       { "value": 1.3,        "sweep": null }
},
"timing": { "entry": { "at": { "param": "entry_time" } }, "exit_time": "15:15:00", "no_reentry_after": null },
"legs": [
  { "id": "ce_short", …, "strike": { "type": "strike_type", "selection": { "param": "strike" } },
    "risk": { "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } }, … }, … },
  { "id": "pe_short", …, the same two fields, … }
],
"exit_conditions": [ { "expr": "combined_premium >= param(\"jump\") * lowest(combined_premium, param(\"w\"))", "exit": "all" } ]
```

A grid over these runs 6 × 3 × 4 × 3 = 216 trials: `jump` has no sweep, so it keeps 1.3 in every one.

A plain run uses each `value`. **A value is a JSON number or a string, and its use decides what it means:**

| Kind | Written as | Used where |
| --- | --- | --- |
| a whole number: a count or paise | `3`, or `4000` for ₹40 | counts: lots, `max_count`, `max_entries`, `range_days`, a positional DTE (0 to 40), `chain_pick` steps, an expression's lengths; paise: every `_paise` field (points stops and targets, premium levels, trailing points, the lock's four amounts, strike-rule premiums, a strike's `min_premium_paise`, `exact_strike`, overall MTM levels and limits, the hybrid stop, breakout buffers), and momentum points. A count and paise are one kind, so one parameter may set both; only each field's own range is checked |
| a percentage | `25` (25%) | `pct` stops, targets, trailing and momentum, `premium_pct`, `activation_decay_percent`, a breakout's `pct` buffer, `slippage.pct_of_premium` |
| a ratio | `0.25` | `straddle_width`'s multiplier, `closest_delta`'s target, `delta_range`, `ruin_level` |
| a time | `"09:20:00"`, with seconds | `timing.entry`'s `at` or `between`, `exit_time`, `no_reentry_after`, `exit_next_day_at`, `exit_at`, `range_start`, `range_end`, and an expression's times |
| a duration | `"15m"` | `timed_trailing.start_after`, and an expression's durations |
| an enum value | `"sell"`, `"OTM2"` | any field with a fixed list of values: `action`, an option's `side`, a future's `slot`, `strike_type`'s `selection`, `straddle_width`'s `direction`, a re-entry's `on`, `square_off`, `trail_to_breakeven`'s `mode`, `overall_momentum`'s `on` and `move`, a breakout's `kind`, `breakout`, `stop_loss_at_range` and future `slot`, the hybrid stop's `mode`, `selection_price`, `on_unresolved_leg` |

**What stays literal:** every `type` key (it picks a shape and the keys that go with it, so a strike rule's, a stop's, an entry's, `check_on`'s and a re-entry's type are never parameters), `check_on`'s timeframe, the `filters` (for an intraday strategy they are adjustments of the result, below), the `session`, the `underlying`, leg ids and the lists that name them, and text such as `name`.

**On the New strategy page:** a numeric box's "set to" choice offers your parameters; the value box takes the field's own unit, so a parameter that sets a paise field is typed in paise even where the page's box takes rupees; a time is typed in full, `09:20:00`; sweep values are separated by spaces or commas.

**Checks at every save:**

- `{"param":"x"}` naming nothing is `E_PARAM_UNKNOWN`; `param("x")` inside an expression naming nothing is `E_EXPR_TYPE`.
- A parameter used as two kinds (a percentage in one field, paise in another; a count and paise are the same kind) is `E_PARAM_TYPE`, and so is a value or a sweep value that does not fit its use: an enum value the field does not list, a time without seconds, `0` lots.
- A swept value that an expression reading it refuses is `E_PARAM_TYPE` at `/parameters/<name>/sweep`.
- Every swept value, a range's included, is held to the limits of the fields that read it, as the strategy's own value is: a value a field refuses (`0` lots, a `pct` stop or target of `0` or below, which would exit at the entry, a ruin level above 1) is `E_PARAM_TYPE` at `/parameters/<name>/sweep`, naming the first such value, the field and why, and how many of the sweep's values are refused.

## Sweep values

`"sweep"` is `null`, a list (`{"values": [...]}`), or a range (`{"from": 15, "to": 40, "step": 5}`, giving 15, 20, 25, 30, 35, 40: every `from + i × step` up to the last at or below `to`, computed exactly from the decimal text).

- A range takes numbers only; sweep times, durations and enum values with `values`.
- `from` above `to`, a `step` not above 0 or an empty list is `E_SWEEP` at save. A repeated value is not checked at save: the sweep is refused with `422` (`E_SWEEP`) when you create it.
- A parameter with no sweep keeps its `value` in every trial. A sweep needs at least one swept parameter, and varies nothing else: no document path is accepted.

## Running a sweep

From the New sweep page, or `POST /api/v1/sweeps` with the strategy, its version, the run settings of [strategies.md](strategies.md#run-settings) and:

| Field | Meaning |
| --- | --- |
| `kind` | `"grid"`: every combination of the swept values (the product of their counts). `"random"`: `samples` distinct combinations, each parameter drawn uniformly over its values |
| `samples`, `seed` | for `random`: at most the grid's size; the seed is a decimal string, derived from the sweep's id when absent, and stored either way, so the same seed draws the same trials |
| `objective` | the metric the trials are ranked by, with no default |

The objectives, each with its direction: **maximise** `net_pnl`, `gross_pnl`, `net_pnl_per_lot`, `win_rate`, `payoff_ratio`, `profit_factor`, `expectancy_trade`, `expectancy_day`, `sqn`, `avg_day`, `win_days_share`, `sharpe`, `sharpe_lo`, `sortino`, `calmar`, `omega_0`, `gain_to_pain`, `recovery_factor`, `ulcer_performance`, `psr_0`; **minimise** `max_drawdown`, `max_drawdown_trading_days`, `max_drawdown_calendar_days`, `intraday_max_drawdown`, `ulcer_index`. `sharpe`, `sharpe_lo`, `sortino`, `ulcer_performance`, `ulcer_index` and `psr_0` need the run's capital, and a sweep that ranks by one without a capital is still accepted: a grid or random sweep then runs every trial but has no best trial, and a walk-forward fails at its first window ("no trial of window N has a value for …").

**The trial cap** is the admin's setting `max_trials_per_sweep`, 5,000 unless set otherwise; a sweep or walk-forward above it answers `413 too_large`. A range or a draw that cannot be expanded answers `422 validation_failed`, whose `details[].problem` is `E_SWEEP`. While the admin's market-hours hold is on, a sweep waits for the close and resumes without rerunning a finished trial.

**Threads** are the admin's settings `sweep_threads_candles` and `sweep_threads_seconds`, read when each wave starts.
- A sweep or walk-forward on candles, or hybrid, steps its trials through each day together on `sweep_threads_candles` threads, reading the day once for the trials it walks at once. Unset, it is 1.
- A per-second one steps `sweep_threads_seconds` threads through each day's trials, reading the day once. Unset, it is 2.
- Each count runs from 1 to 64 and is cut to the cores the app has at that moment.
- A trial's files are the same on any count of threads.

**Every trial is a run** (`kind: "trial"`) with its fills, daily table, trades, path, `metrics.json` and base view, but a per-second trial keeps no second-by-second equity and no events: its page draws the equity day by day, and **Events** on its Trades tab and the why of each trade's legs say that a trial keeps no event log. A trial on candles keeps its single run's files, those included. A trial gets no analysis, attribution or margin when its sweep ends; its page says so, and the owner can ask for each there, or run the trial's parameters as a single run. The sweep page lists them (`GET /api/v1/sweeps/{id}/trials`), draws a heatmap over any two parameters with the others held at the best trial's values (`…/surface`), and opens each trial like a run. You can adjust a trial's result (a VIX threshold, the DTE set, the slippage percentage) as you adjust a run's, and each new adjustment counts as one more trial.

## Walk-forward

`POST /api/v1/sweeps/walk-forward` (the Walk-forward section of the New sweep page) takes the same fields, a `split` of exactly four fields, and beside it an optional `cpcv_groups`:

| Field | Meaning |
| --- | --- |
| `split.in_sample_days`, `split.out_of_sample_days`, `split.step_days` | counted in sessions, each at least 1; the step must be at least the out-of-sample length, so tested windows never overlap |
| `split.anchored` | `true`: every in-sample starts at the range's first session and grows; `false`: it slides |
| `cpcv_groups` | a top-level field, not part of `split`: the S of the validation figures' CSCV and CPCV, even, at least 2, and at most the sessions in the range or 20, whichever is smaller; 16 when absent |

In each window the sweep runs on the in-sample, the best trial by the objective is frozen, and it runs on the out-of-sample after an **embargo**: the longest hold a trial's document allows (0 sessions for an intraday strategy, 1 for BTST, `entry_dte − exit_dte` for positional), the largest over all the sweep's trials. A trial whose holding runs past the embargo fails the job rather than report a leaky result. A trade spanning an in-sample's end, or still open at a tested window's end, is purged with everything entered from its decision on (`trades_dropped` on the trial). The result is the **stitched out-of-sample equity curve**, the parameters chosen in each window (stable or jumping), each window's walk-forward efficiency, in the analysis's window table beside the window's two means, its out-of-sample sessions and a warning (the window's mean daily net P&L out of sample over the same for the trial chosen in sample, null when that in-sample mean is not above 0; a ratio of two noisy means, read as a note below 60 sessions out of sample), and every trial, recorded. A range too short for one window, a step under the out-of-sample length or a length of 0 answers `422 validation_failed` with the problem `E_SWEEP`.

## The hold-out

Lock the most recent dates of a strategy before you run anything over them (the Hold-out tab of the strategy's page, or `POST /api/v1/strategies/{id}/holdout` with `from_date` and `to_date`). The lock guards only new work: while it is locked and unspent, every new run, sweep, walk-forward or replay of that strategy whose dates touch it answers `409 holdout_locked`, but results already finished over those dates stay readable and adjustable, so a lock placed after you have looked protects nothing. The lock holds the strategy's whole **family of copies** among your own strategies, whichever of them it is on: the original, its copies and copies of those. A run of any of them over the locked dates gets the same answer, which names the strategy that holds the lock, so copying a strategy does not get around it, and a lock on an experimental copy holds the original too. A copy you gave to another user is not held, and nothing tells them of the lock. Run setup and sweep setup say so under the dates, before you start: they name the locked dates and the strategy that holds them, and **Start** stays off until your dates are clear of them. Where two of a family hold locks over the same dates, spend the one locked first; the other waits for it. Removing a strategy ends what its lock held of the others. A lock is refused with `409 conflict` while a run of the strategy, or of another of yours in its family, over those dates is queued or running, and while the strategy already holds an unspent hold-out: it holds one at a time. You spend it once, with one run of the version and settings you chose (`POST /api/v1/holdouts/{id}/spend`); a second spend is `409 conflict`, and a hold-out cannot be unlocked unspent. Its dates are then spent for good: a new lock that shares even one day with them answers `409 holdout_spent` and names the spent hold-out, also when its run failed or was cancelled, while the days beside it can be locked. A copy of the strategy is a strategy of its own, with hold-outs of its own, but copying does not make seen dates unseen: dates spent by the strategy a copy came from, or by any strategy before that one, cannot be locked by the copy, and the answer gives those dates and nothing else about whose they are. Among your own strategies it works both ways: dates that a copy of yours spends are spent for the original and for your other copies too, and the answer names the strategy and the run that spent them. What another user does with a copy you gave them never stops the strategy it came from, and nothing tells you of it. The spending run's result is labelled with `family_trials_before`, how many trials the strategy's ledger held before it.

## The trial ledger: why every trial counts

Every run belongs to a **family**: one strategy, all its versions, over one exact date range and data mode. Every sweep trial, walk-forward trial, plain run and adjustment of it is recorded with its daily P&L series, and a deleted sweep keeps its count. So ten manual edits are ten trials, and ten VIX thresholds tried on one result are ten more. A range one day different is a new family, and overlapping ranges do not count each other: a known limit, which leaves the counts below less strict than they should be.

**Why the count matters.** Among N strategies with no edge, the best looks better the more you try. With the trials' Sharpe ratios spread with variance V, the expected best is about √V × ((1 − γ) Z⁻¹(1 − 1/N) + γ Z⁻¹(1 − 1/(N e))), γ = 0.5772: with V = 1, 1.575 at N = 10, 2.531 at N = 100 and 3.255 at N = 1,000. No fixed threshold survives enough searching, so the deflated figures below raise the bar with the family's count.

## The validation figures

Every sweep and walk-forward ends with `validation` (the sweep result's **Is it real** tab, `GET /api/v1/sweeps/{id}`). Each scope (the sweep, or one walk-forward window's in-sample) names its trials (`trials_total`, `trials_left_out`), the family's (`family_trials`, `family_left_out`, `flat_trials`: trials that never traded, which count with a Sharpe of 0), its `sessions`, `sessions_left_out` and `sessions_per_year`, and the `best` trial by the objective. Every series is first cut to the sessions all the trials share, and the sessions dropped that way are counted in `sessions_left_out`. **The Sharpe ratio here is a daily Sharpe of raw P&L** (`sharpe_basis`: mean over standard deviation of daily net P&L, with no risk-free deduction and no annualising), so it reads about √A ≈ 16 times lower than a run's annualised `sharpe`. Only `backtest_length.annual_sharpe` is on a run's scale.

| Figure | Over | What it says | How to read it |
| --- | --- | --- | --- |
| `adjusted_p_values` | the family | each of the sweep's trials, ranked against the whole family: its Newey–West t of mean daily P&L and the one-sided normal p of that t, adjusted by **Holm** (controls the chance of any false positive), **Benjamini–Hochberg** (the expected share of false discoveries, for independent or positively related tests) and **Benjamini–Yekutieli** (the same under any dependence, stricter) | a trial whose adjusted p is below your level survives that correction; sweep trials are strongly related, so Holm and BY are conservative |
| `deflated_sharpe` | the family | `probability`: the probabilistic Sharpe ratio of the best trial against `benchmark`, the best Sharpe expected from `effective_trials` trials of no skill (`trials`, `average_correlation`, `sharpe_variance`, the best's `skew` and `kurtosis`) | above `threshold` (0.95) rejects "no edge" at 5% after the search; below it, the best is consistent with luck |
| `backtest_length` | the family | `years`: the minimum history for `effective_trials` trials not to produce `annual_sharpe` by chance, beside `years_available` | `years` above `years_available` means the history is too short for this many trials |
| `haircut` | the family | Harvey and Liu: the best trial's plain t = daily Sharpe × √T and its two-sided Student-t p (1 for a losing trial), the p adjusted for the family by Bonferroni, Holm and BHY, and the Sharpe ratio each leaves (`sharpe`, `haircut` as a share lost) | a haircut over 50% is common for modest Sharpe ratios; the held `sharpe` is the honest one |
| `t_hurdle` | this sweep | the best trial's Newey–West t beside the `hurdle` of 3.0 | Harvey, Liu and Zhu's bar for a newly found strategy, where a single test would ask 2.0 |
| `pbo` | this sweep | the probability of backtest overfitting by CSCV: the sessions split into `groups` (16, or the walk-forward's `cpcv_groups`), every half chosen as in-sample over `combinations`, and how often the split's chosen trial ranks at or below the median out of sample. In each split the chosen trial is the one with the highest in-sample daily Sharpe, whatever the sweep's objective | `threshold`, 0.05, is the paper's customary cut-off, shown beside the figure and enforced nowhere; 0.5 means picking the best is no better than picking at random. With few trials it is coarse |
| `degradation` | this sweep | the slope and intercept of out-of-sample against in-sample Sharpe of each split's chosen trial (the same Sharpe-chosen trial as `pbo`), and their means | a negative slope means a better in-sample result predicts a worse one out of sample |
| `out_of_sample_loss` | this sweep | the share of splits whose Sharpe-chosen trial lost out of sample | high even when PBO is low means the whole family loses forward |
| `cpcv_paths` | this sweep | combinatorially purged cross-validation on CSCV's groups: each split's Sharpe-chosen trial carried to its test groups, joined into `paths` out-of-sample paths, their median Sharpe, `spread` and the share `below_zero` | a distribution of forward results instead of one |
| `plateau` | this sweep | the best cell's objective (`value`) beside its `neighbours` (every tried cell within one step in every parameter, of `possible`): their `median`, `median_ratio`, the share with positive net P&L and the `worst` | a ratio near 1 and a high positive share is a plateau; a low ratio is an isolated peak |

A figure that cannot be worked out is `null` with an `unknown` reason, never worked over the survivors:

| `unknown` | Means |
| --- | --- |
| `trial_left_out` | a trial the figure needs has an unknown day or a missing series |
| `objective_unknown` | a trial that traded has no value for the objective (a ratio without capital) |
| `constant_series` | a trial's P&L is the same non-zero amount every session, or on every session of one CSCV half, so it has no Sharpe ratio there |
| `too_few_sessions`, `too_few_trials` | fewer than 4 sessions, or a CSCV half too short; fewer than 2 trials |
| `too_many_splits`, `groups_not_even`, `groups_above_sessions` | S above 20, odd, or above the sessions |
| `ragged_series` | the trials' series differ in length: a guard that cannot occur, since every series is first cut to the shared sessions |
| `no_p_value`, `no_sharpe_error` | a p-value or a Sharpe ratio's standard error cannot be worked out |
| `sharpe_not_positive` | the best Sharpe is not above 0, so there is nothing to haircut or protect |
| `no_in_sample_spread` | the in-sample results do not vary, so degradation has no slope |
| `off_the_grid`, `no_neighbours` | a trial's values are not on the declared grid; the best cell has no tried neighbour |
| `carries_positions` | a BTST or positional strategy: CPCV paths need trade spans; its PBO is shown, marked unpurged |
| `stopped` | the job was stopped before the figure finished; a stopped job writes no `validation` at all, so this is never served |


Beside these, every run and trial reports its own inference figures: `psr_0`, `min_trl` (the track record a Sharpe that size needs) and `t_stat_nw`. The archive holds months, not years: at 68 sessions, a probabilistic Sharpe of 0.95 against zero needs an annualised Sharpe of about 3.2, so most results honestly read "track record too short".

## Using sweeps well

- **Decide what you will test before you look,** and sweep few values. Each one is a trial on the ledger, and the deflated figures charge for it.
- **Look for a plateau, not a peak.** A good setting has good neighbours: if k = 3 makes money and k = 2 and k = 4 lose, k = 3 is probably noise. Read `plateau` and the heatmap before the best trial's number.
- **The best trial is flattered.** It was chosen for its result, so its result overstates what it will do next. Read `deflated_sharpe`, `haircut` and `pbo` beside it.
- **Check it forward.** A walk-forward shows whether choosing the best on past days works on the next days; a hold-out locked before you began gives one untouched test. Spend the hold-out once, at the end.
- **Compare it with chance.** A strategy can make money because the market paid anyone who held its position in those weeks, not because its signal works: a sold option earns its decay whenever it is held. The test is whether the signal's entries beat the same trade entered at random moments with the same time of day and DTE. The app has no random-entry null of its own, but you can build one by hand, as the worked example below does. The null is a different strategy, so its trials go on its own ledger and do not deflate the signal's.
- **Mind the sample.** Report how many trades each trial rests on, and remember that 20 entries over one market spell can come out either way.

## Worked example: from a sweep to a hold-out

This walks one idea from a first sweep to its one untouched test. The idea is example D of [expressions.md](expressions.md#worked-examples): buy the ATM call when the current future's RSI on 5-minute bars crosses above a level while the bar closed above its VWAP. The steps say what to do and what to read. What the figures say depends on your data.

1. **Lock a hold-out first.** On the strategy's Hold-out tab, lock its most recent weeks before you run anything over them. From then on no run, sweep, walk-forward or replay of this strategy may touch those dates until you spend the hold-out.
2. **Declare the parameters.** Edit the strategy as a new version and make the RSI's length, its level and the leg's stop parameters. The leg's stop becomes `{ "type": "pct", "value": { "param": "sl_pct" } }`, and:

   ```json
   "parameters": {
     "n":      { "value": 14, "sweep": { "values": [7, 14, 21] } },
     "level":  { "value": 50, "sweep": { "values": [50, 55, 60] } },
     "sl_pct": { "value": 30, "sweep": { "from": 20, "to": 40, "step": 10 } }
   },
   "entry": { "type": "condition", "max_entries": 2,
     "expr": "rsi(bar(future(\"current\"), \"5m\").close, param(\"n\")) crosses_above param(\"level\") and bar(future(\"current\"), \"5m\").close > vwap(bar(future(\"current\"), \"5m\"))" },
   "exit_conditions": [ { "expr": "rsi(bar(future(\"current\"), \"5m\").close, param(\"n\")) < 40", "exit": "all" } ]
   ```

   A grid of these runs 3 × 3 × 3 = 27 trials. Write down now which result would make you drop the idea.
3. **Run a grid sweep** from the New sweep page, over the days before the hold-out. Choose the objective before you look. A ratio such as `sharpe` needs the run's capital; `net_pnl` and `expectancy_day` do not. The Jobs page shows it running.
4. **Read the Summary and Heatmap tabs.** The Summary shows the best trial's tiles and every trial, each opening as a run. On the Heatmap, put `n` against `level` with `sl_pct` held at the best trial's value. A broad region of good cells is a plateau; one good cell among poor ones is a peak, and probably noise.
5. **Read the Is it real tab,** in this order:
   - `trials_total` and `family_trials`: how many trials the figures charge for.
   - `deflated_sharpe.probability` beside its `threshold` of 0.95: below it, the best is consistent with luck after this many trials.
   - `pbo`: near 0.5, picking the best is no better than picking at random.
   - `plateau`: a `median_ratio` near 1 and a high share of profitable neighbours support the best cell.
   - `haircut`: the Sharpe ratio left after the search, the honest one.
   - `backtest_length`: `years` above `years_available` means the history is too short for this many trials.
6. **Run a walk-forward** of the same parameters: tick Walk-forward on the New sweep page and set the windows in sessions, for example 40 in sample, 10 out of sample and a step of 10, sliding. Read the stitched out-of-sample curve first, then whether the chosen parameters stay put from window to window or jump, then the walk-forward efficiency. Each window's in-sample has its own card on the Is it real tab.
7. **Read the trial ledger.** Every step above added trials to the strategy's family over that range: the sweep's 27, every walk-forward window's in-sample trials and its tested one, each plain run and each adjustment. The sweep result's header gives the strategy's lifetime count. A next sweep over the same range charges for all of them, so a long search raises the bar the deflated figures set.
8. **Build a random-entry null by hand.** On the New strategy page, make a second strategy with the same underlying, leg, stop and exit, but an entry at a time, the time a parameter swept every 15 minutes across the signal's window:

   ```json
   "parameters": {
     "t": { "value": "09:45:00", "sweep": { "values": [
       "09:45:00", "10:00:00", "10:15:00", "10:30:00", "10:45:00", "11:00:00", "11:15:00", "11:30:00", "11:45:00", "12:00:00",
       "12:15:00", "12:30:00", "12:45:00", "13:00:00", "13:15:00", "13:30:00", "13:45:00", "14:00:00", "14:15:00", "14:30:00" ] } },
     "sl_pct": { "value": 30, "sweep": null }
   },
   "timing": { "entry": { "at": { "param": "t" } }, "exit_time": "15:15:00", "no_reentry_after": null },
   "entry": { "type": "at_time" },
   "exit_conditions": [ { "expr": "rsi(bar(future(\"current\"), \"5m\").close, 14) < 40", "exit": "all" } ]
   ```

   Keep the settings the walk-forward chose; here they are the starting values. Sweep it over the same days as the signal, with the same run settings. Each trial is the same trade entered at one time on every day. Then compare outside the app, from each run's trades (the Trades tab, or `GET /api/v1/runs/{id}/trades`):
   - give each of the signal's trades the null trades at its own 15-minute slot, on days of its own DTE;
   - draw one null trade for each signal trade, take the mean, and repeat many times;
   - the one-sided p-value is (1 + the draws whose mean is at or above the signal's) ÷ (the draws + 1).

   A small p says the signal's entries beat the same trade entered at random at the same time and DTE. A large one says the market paid the trade, whenever it was made. With few trades, neither is certain.
9. **Spend the hold-out once.** Choose the version and settings before you look, from the walk-forward rather than the sweep's best trial, and spend the hold-out on the Hold-out tab: one run over the locked dates. Compare it with the walk-forward's out-of-sample results, not with the sweep's best. Its result is labelled with `family_trials_before`, the trials searched before it. The null swept over the same dates gives its comparison too.

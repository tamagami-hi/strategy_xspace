# Parameters, sweeps and telling a real edge from a lucky one

**Status: written 2026-11-29 from the code at `1eac4dc` (`ssp-core::spec::params`, `ssp-core::sweep`, `ssp-core::validation`, `ssp-app`'s sweep routes), checked against [analytics-plan](../engine/next/analytics-plan.md) §2, §4 and §5, [http-api](../plans/next/http-api.md) §5 and [the validation reference](../engine/reference/validation-and-overfitting.md); corrected to the code as it changes (RULES.md rule 21).** A sweep runs one strategy many times, each time with different values of its declared parameters, and ranks the runs by a metric you choose. That makes it a search, and a search always finds something that looks good. This page says how to declare parameters, how to run sweeps, walk-forwards and a hold-out, and how to read the figures that say how much of the best result is luck.

## Parameters

A parameter is a named value in the document's `parameters` object ([strategies.md](strategies.md)), used in place of a field's value with `{"param": "name"}`, or inside an expression with `param("name")` ([expressions.md](expressions.md)):

```json
"parameters": {
  "sl_pct":     { "value": 25,         "sweep": { "from": 15, "to": 40, "step": 5 } },
  "entry_time": { "value": "09:20:00", "sweep": { "values": ["09:20:00", "09:30:00", "09:45:00"] } },
  "w":          { "value": "15m",      "sweep": { "values": ["5m", "10m", "15m", "20m"] } },
  "strike":     { "value": "ATM",      "sweep": { "values": ["ATM", "OTM1", "OTM2"] } },
  "k":          { "value": 3,          "sweep": null }
},
"risk": { "stop_loss": { "type": "pct", "value": { "param": "sl_pct" } }, … },
"timing": { "entry": { "at": { "param": "entry_time" } }, … },
"strike": { "type": "strike_type", "selection": { "param": "strike" } }
```

A plain run uses each `value`. **A value is a JSON number or a string, and its use decides what it means:**

| Kind | Written as | Used where |
| --- | --- | --- |
| a whole number: a count or paise | `3`, or `4000` for ₹40 | counts: lots, `max_count`, `max_entries`, `range_days`, a positional DTE (0 to 40), `chain_pick` steps, an expression's lengths; paise: every `_paise` field (points stops and targets, premium levels, trailing points, the lock's four amounts, strike-rule premiums, `exact_strike`, overall MTM levels and limits, the hybrid stop, breakout buffers), and momentum points. A count and paise are one kind, so one parameter may set both; only each field's own range is checked |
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

## Sweep values

`"sweep"` is `null`, a list (`{"values": [...]}`), or a range (`{"from": 15, "to": 40, "step": 5}`, giving 15, 20, 25, 30, 35, 40: every `from + i × step` up to the last at or below `to`, computed exactly from the decimal text).

- A range takes numbers only; sweep times, durations and enum values with `values`.
- `from` above `to`, a `step` not above 0 or an empty list is `E_SWEEP` at save. A repeated value is not checked at save: the sweep is refused with `422` (`E_SWEEP`) when you create it.
- A parameter with no sweep keeps its `value` in every trial. A sweep needs at least one swept parameter, and varies nothing else: no document path is accepted.

## Running a sweep

From the Sweep setup page, or `POST /api/v1/sweeps` with the strategy, its version, the run settings of [strategies.md](strategies.md#run-settings) and:

| Field | Meaning |
| --- | --- |
| `kind` | `"grid"`: every combination of the swept values (the product of their counts). `"random"`: `samples` distinct combinations, each parameter drawn uniformly over its values |
| `samples`, `seed` | for `random`: at most the grid's size; the seed is a decimal string, derived from the sweep's id when absent, and stored either way, so the same seed draws the same trials |
| `objective` | the metric the trials are ranked by, with no default |

The objectives, each with its direction: **maximise** `net_pnl`, `gross_pnl`, `net_pnl_per_lot`, `win_rate`, `payoff_ratio`, `profit_factor`, `expectancy_trade`, `expectancy_day`, `sqn`, `avg_day`, `win_days_share`, `sharpe`, `sharpe_lo`, `sortino`, `calmar`, `omega_0`, `gain_to_pain`, `recovery_factor`, `ulcer_performance`, `psr_0`; **minimise** `max_drawdown`, `max_drawdown_trading_days`, `max_drawdown_calendar_days`, `intraday_max_drawdown`, `ulcer_index`. `sharpe`, `sharpe_lo`, `sortino`, `ulcer_performance`, `ulcer_index` and `psr_0` need the run's capital, and a sweep that ranks by one without a capital is still accepted: a grid or random sweep then runs every trial but has no best trial, and a walk-forward fails at its first window ("no trial of window N has a value for …").

**The trial cap** is the admin's setting `max_trials_per_sweep`, 5,000 unless set otherwise; a sweep or walk-forward above it answers `413 too_large`. A range or a draw that cannot be expanded answers `422 validation_failed`, whose `details[].problem` is `E_SWEEP`. While the admin's market-hours hold is on, a sweep waits for the close and resumes without rerunning a finished trial.

**Every trial is a run** (`kind: "trial"`) with its fills, daily table, trades, path, `metrics.json` and base view, but no equity curve and no events. The sweep page lists them (`GET /api/v1/sweeps/{id}/trials`), draws a heatmap over any two parameters with the others held at the best trial's values (`…/surface`), and opens each trial like a run. You can adjust a trial's result (a VIX threshold, the DTE set, the slippage percentage) as you adjust a run's, and each new adjustment counts as one more trial.

## Walk-forward

`POST /api/v1/sweeps/walk-forward` (the Walk-forward section of the sweep page) takes the same fields, a `split` of exactly four fields, and beside it an optional `cpcv_groups`:

| Field | Meaning |
| --- | --- |
| `split.in_sample_days`, `split.out_of_sample_days`, `split.step_days` | counted in sessions, each at least 1; the step must be at least the out-of-sample length, so tested windows never overlap |
| `split.anchored` | `true`: every in-sample starts at the range's first session and grows; `false`: it slides |
| `cpcv_groups` | a top-level field, not part of `split`: the S of the validation figures' CSCV and CPCV, even, at least 2, and at most the sessions in the range or 20, whichever is smaller; 16 when absent |

In each window the sweep runs on the in-sample, the best trial by the objective is frozen, and it runs on the out-of-sample after an **embargo**: the longest hold a trial's document allows (0 sessions for an intraday strategy, 1 for BTST, `entry_dte − exit_dte` for positional), the largest over all the sweep's trials. A trial whose holding runs past the embargo fails the job rather than report a leaky result. A trade spanning an in-sample's end, or still open at a tested window's end, is purged with everything entered from its decision on (`trades_dropped` on the trial). The result is the **stitched out-of-sample equity curve**, the parameters chosen in each window (stable or jumping), the walk-forward efficiency (the mean daily net P&L out of sample over the same for the trials chosen in sample, null when that in-sample mean is not above 0), and every trial, recorded. A range too short for one window, a step under the out-of-sample length or a length of 0 answers `422 validation_failed` with the problem `E_SWEEP`.

## The hold-out

Lock the most recent dates of a strategy before you run anything over them (the hold-out panel on the strategy's page, or `POST /api/v1/strategies/{id}/holdout` with `from_date` and `to_date`). The lock guards only new work: while it is locked and unspent, every new run, sweep, walk-forward or replay of that strategy whose dates touch it answers `409 holdout_locked`, but results already finished over those dates stay readable and adjustable, so a lock placed after you have looked protects nothing. A lock is refused with `409 conflict` while a run of the strategy over those dates is queued or running, and while the strategy already holds an unspent hold-out: it holds one at a time. You spend it once, with one run of the version and settings you chose (`POST /api/v1/holdouts/{id}/spend`); a second spend is `409 conflict`, and a hold-out cannot be unlocked unspent. Once it is spent, a new lock is accepted. Its result is labelled with `family_trials_before`, how many trials the strategy's ledger held before it.

## The trial ledger: why every trial counts (VAL-1)

Every run belongs to a **family**: one strategy, all its versions, over one exact date range and data mode. Every sweep trial, walk-forward trial, plain run and adjustment of it is recorded with its daily P&L series, and a deleted sweep keeps its count. So ten manual edits are ten trials, and ten VIX thresholds tried on one result are ten more. A range one day different is a new family, and overlapping ranges do not count each other: a known limit, which leaves the counts below less strict than VAL-1 intends.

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
| `carries_positions` | a BTST or positional strategy: CPCV paths need trade spans; its PBO is shown, marked unpurged (VAL-9) |
| `stopped` | the job was stopped before the figure finished; a stopped job writes no `validation` at all, so this is never served |

Beside these, every run and trial reports the per-run inference of analytics-plan §2: `psr_0`, `min_trl` (the track record a Sharpe that size needs) and `t_stat_nw`. The archive holds months, not years: at 68 sessions, a probabilistic Sharpe of 0.95 against zero needs an annualised Sharpe of about 3.2, so most results honestly read "track record too short".

## Using sweeps well

- **Decide what you will test before you look,** and sweep few values. Each one is a trial on the ledger, and the deflated figures charge for it.
- **Look for a plateau, not a peak.** A good setting has good neighbours: if k = 3 makes money and k = 2 and k = 4 lose, k = 3 is probably noise. Read `plateau` and the heatmap before the best trial's number.
- **The best trial is flattered.** It was chosen for its result, so its result overstates what it will do next. Read `deflated_sharpe`, `haircut` and `pbo` beside it.
- **Check it forward.** A walk-forward shows whether choosing the best on past days works on the next days; a hold-out locked before you began gives one untouched test. Spend the hold-out once, at the end.
- **Compare it with chance.** A credit spread earns its premium whenever it is sold, so "it made money" is not "the signal works". The test is whether the signal's entries beat the same trade entered at random moments with the same time of day and DTE (the validation reference §1). **The engine has no random-entry null yet** (analytics-plan §5 defers it), but you can build one by hand: copy the strategy, make its entry `at_time` with `timing.entry.at` a parameter, sweep that time over the day in `values` (every 5 minutes, say), run it over the same days, and compare the signal's trades with the null's cells on the same time and DTE outside the app. The null is a different strategy, so its trials go on its own ledger and do not deflate the signal's.
- **Mind the sample.** Report how many trades each trial rests on, and remember that 20 entries over one market spell can come out either way.

## Worked example: the spike test

The spike test of 2026-11-29 ran on the live app (0.1.1-dev.1075), and [its report](../engine/reports/2026-11-29/spike-tests.md) holds the figures below, with the scripts and data beside it. It ran six grid sweeps over six TEST strategies, 22 trials in all: four spike-score strategies (NIFTY and SENSEX, call and put credits) with k swept over 2, 3, 4 and 5, which are the 16 trials of the tables here, and two NIFTY strategies on CalSpread Spike's raw percentage rule with 3 values each. Each sells the ATM option and buys OTM4 on the same side when ATM IV spikes and the spot has moved toward the short strike over 15 minutes ([expressions.md](expressions.md#worked-examples), example A): one lot, exit 15:15, no stops, `next_touch` with a 1 s delay, brokerage excluded. The range was 2026-07-23 to 2026-11-27 with untrusted days left out (60 days run), but the score needs 20 complete earlier sessions, so it first traded on 2026-10-12, about 33 trading days.

**The sweep** of k (entries, net P&L):

| Strategy | k = 2 | k = 3 | k = 4 | k = 5 |
| --- | --- | --- | --- | --- |
| NIFTY call credit | 26, −₹21,551 | 18, −₹10,484 | 11, −₹5,041 | 6, +₹1,863 |
| NIFTY put credit | 30, +₹6,449 | 24, +₹16,051 | 13, +₹11,332 | 5, +₹8,358 |
| SENSEX call credit | 28, −₹20,143 | 22, −₹11,682 | 9, −₹7,367 | 5, +₹1,667 |
| SENSEX put credit | 30, +₹7,147 | 26, +₹5,956 | 13, −₹275 | 5, −₹2,239 |

Read naively, the NIFTY put credit at k = 3 is the find: +₹16,051 on 24 spreads, with profitable neighbours. Three cautions apply before believing it. Each cell rests on 5 to 30 entries over one spell. Each strategy over one range is its own family, so this one's ledger holds only its 4 trials, and the deflated figures discount the best of 4, although 22 related settings were tried across the six strategies: the search was wider than the ledger can see. And a put credit may simply have paid in those weeks.

**The random-entry null,** built by hand as above: four null strategies with the same spreads, entered `at_time` swept every 5 minutes from 09:20 to 15:00 (69 values), over 2026-10-12 to 2026-11-27: 276 runs, finished in under 15 minutes, giving 2,206 NIFTY and 2,205 SENSEX day-and-time cells. Each spike spread drew one cell from the cells at its own 5-minute slot on days of its own DTE, and each comparison ran 9,999 draws (seed 20261129), with p = (1 + #{null mean ≥ spike mean}) / (9,999 + 1), one-sided.

The null alone: a NIFTY put credit entered at any 5-minute mark made +₹261 a spread on average and won 61% (1,342 of 2,206); NIFTY call credits made −₹478 and won 46%; SENSEX puts +₹197 (58%), SENSEX calls −₹374 (44%). **This spell favoured selling puts, whenever they were sold.**

The spike entries against the time-and-DTE null (spreads: spike mean against null mean, p):

| Strategy | k = 2 | k = 3 | k = 4 | k = 5 |
| --- | --- | --- | --- | --- |
| NIFTY put | 30: +₹215 vs +₹296, 0.57 | 24: +₹669 vs +₹427, 0.32 | 13: +₹872 vs +₹530, 0.23 | 5: +₹1,672 vs +₹798, 0.09 |
| SENSEX put | 30: +₹238 vs +₹103, 0.29 | 26: +₹229 vs +₹212, 0.47 | 13: −₹21 vs +₹153, 0.71 | 5: −₹448 vs −₹123, 0.73 |
| NIFTY call | 26: −₹829 vs −₹647, 0.65 | 18: −₹582 vs −₹649, 0.46 | 11: −₹458 vs −₹371, 0.57 | 6: +₹311 vs −₹401, 0.29 |
| SENSEX call | 28: −₹719 vs −₹662, 0.57 | 22: −₹531 vs −₹459, 0.58 | 9: −₹819 vs −₹693, 0.57 | 5: +₹333 vs −₹648, 0.13 |

**What it shows:**

- The put side's profit was the market's: every one of the 16 trials sits within noise of random entry at the same time and DTE. The lowest p is 0.09, and 16 tests at 0.05 would give about one false positive by chance alone.
- NIFTY put's excess over the null grows with k (+₹242 at k = 3, +₹342 at k = 4, +₹874 at k = 5), which fits a small edge and fits chance just as well.
- One spread's P&L varies by about ₹2,300 (the sample SD was ₹2,273 for k = 3's NIFTY put spreads, and ₹1,927 at 12:00 and ₹3,404 at 09:20 for the null). Telling a ₹240 excess from noise at two standard errors takes about (2 × 2,300 / 240)² ≈ 350 spreads; a ₹700 excess would take about 40.
- Even the premise of fading a spike is weak: on NIFTY outside expiry days, ATM IV fell only about 0.085 vol points more than at random moments over the 15 to 30 minutes after a k = 3 spike, too little to pay for trading it, and after spot-up or expiry-day spikes it kept rising (the report's §4).
- The next honest steps are more days (the score's own warm-up eats the first 20 sessions of any range), a hold-out locked on days no sweep has seen, and the same null run again on them.

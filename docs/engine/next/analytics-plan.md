# Analytics: a plan

**Status: decided 2026-10-29 (ANA-1 to ANA-7, VAL-1 to VAL-3, PY-1, PY-2), and revised the same day for the operator's second round: results are adjusted without a rerun (§3), capital is entered per run and margin comes later (§1), and the Python analyses run on their own after every run ([analytics-worker](analytics-worker.md)); then after two readiness reviews (the exact Sharpe and Sortino, the `metrics.json` keys, the regime definitions, sweeps over declared parameters, the hold-out's table); the S table's session named as the underlying's exchange's on 2026-10-30 (the platform's PRJ-9, §1). VAL-5 to VAL-9 and ANA-10 (2026-11-04 and 2026-11-05) are written into §2, §4 and §5. Built: §2's `metrics.json`, every key, for every view and trial (A4, 2026-10-31, then B7, `bd1e225`); §4's sweeps, walk-forwards, trial ledger and hold-out; §5's R-sweep figures; and the worker's analyses, as [analytics-worker](analytics-worker.md) says (B7, to 2026-11-05, the `engine`, `product`, `validation`, `analytics` and `metrics` tracks, [the engine's build log](../../records/buildlog.json) B7). §13 lists what is not built.** What every run reports, what a user can ask for, how a sweep and a walk-forward are run and recorded, and how the platform tells a real edge from a lucky one. It rests on two researched references, which hold the formulas, the sources and the library calls: [validation and overfitting](../reference/validation-and-overfitting.md) and [returns, risk, volatility and regimes](../reference/return-risk-and-regime-analytics.md) (written "the validation reference" and "the risk reference" below). Where this plan and a reference differ on a formula, the reference is corrected or this plan is, in the same change (rule 20).

## 1. What the analytics answer, and the principles

A user fine-tuning a strategy asks five questions, and every analysis here answers one of them:

1. **What happened?** P&L, trades, costs, drawdowns, the best and worst days (§2).
2. **Where does it work?** By days to expiry, weekday, time of day, leg, volatility and regime (§3, §6).
3. **Is it real?** Hypothesis tests, out-of-sample results, the deflated Sharpe ratio, the probability of backtest overfitting, multiple-testing corrections (§4, §5).
4. **What could happen next?** Bootstrap intervals, Monte Carlo paths of drawdown and ruin, behaviour in volatility clusters (§5, §6).
5. **How big should it trade?** Kelly and its fractions, risk of ruin (§8).

**Principles, each from the references:**

- **Rupees first.** Every run reports P&L in rupees, which needs no assumption. A ratio of returns needs a capital base, and that is the capital entered for the run (ANA-7), fixed, never compounded; a run without one shows rupee metrics only and "needs capital" beside each ratio (the risk reference §1). Return percentages, drawdown percentages and Kelly's fraction depend on the figure entered. **So do the Sharpe and Sortino ratios, once the risk-free rate is deducted** (below): with daily P&L Pₜ, capital C and the day's rate rfₜ, the excess return is Pₜ/C − rfₜ/A, so with a constant rate the ratio is (mean(P) − C·rf/A) / sd(P), which moves with C; only the Calmar ratio, rupees over rupees, does not. **Return on the margin the positions actually blocked** is a later feature of its own (ANA-7): it needs the exchanges' daily SPAN files, which the archive does not hold, so nothing here is labelled "return on margin".
- **The history is short, and every result says so.** The archive holds 55–68 sessions per source. At T = 68, a probabilistic Sharpe ratio of 0.95 against zero needs an annualised Sharpe of about 3.2 under normal returns; an annualised 2 needs about 171 sessions (about 219 with skew −2 and kurtosis 10) (the validation reference). Every p-value and ratio is shown beside the **minimum track record length** it would need, and a result whose sample is shorter is labelled "track record too short", not hidden.
- **No trade is zero; no data is a gap.** A session the strategy did not trade counts as P&L 0, and so does a session a filter removed (`filtered`: standing aside is part of the strategy; [simulator](simulator.md) §10); a session missing from the archive for that source (`no_data`), or a schema-1 index day left out (`axis_untrusted`, row 28), is excluded from every series and test, never filled (rule 5).
- **Annualisation and the risk-free rate are configured, never defaulted** (rule 7), and exact:
  - **A, the sessions per year** = (the run's session days, the series' length *n*) × 365.25 / (the calendar days from the range's first session to its last, inclusive). Sixty-eight sessions over 98 calendar days give A ≈ 253.4. The value is shown beside every annualised number.
  - **rfₜ** is the repo rate in force on day *t* in the admin's `risk_free_rates` (ENG-8), a decimal per year; `run.json` lists the rows used. If any day of the series has no row in force, nothing is deducted on any day and the ratio is labelled "Sharpe of P&L".
  - **The daily excess return** eₜ = Pₜ / C − rfₜ / A, over every session day of the series (traded, `no_trade` and `filtered` days; never `no_data`).
  - **Sharpe** = mean(e) / sd(e) × √A, sd the sample standard deviation (divisor *n* − 1). **Sortino** = mean(e) / DD × √A, with the downside deviation DD = √(Σ min(eₜ, 0)² / *n*) over all *n* days, the target 0 on excess returns. **Calmar** = A × mean(P) / the maximum drawdown in rupees, needing no capital.
- **Flat days are counted, and said.** An intraday option strategy trades on some days only. Every ratio is computed over all session days in the range, with zero on days it did not trade, and shows **π, the share of days traded**, beside it; a ratio over active days only is labelled so and never annualised by √252 (the risk reference §1: active-day Sharpe × √252 overstates by 1/√π, about 2.2× for an expiry-day strategy).
- **Annualisation is honest.** The Sharpe ratio is also shown with Lo's autocorrelation correction (the risk reference §1, Lo 2002 eq. 20).
- **Every number carries its evidence (ANA-2):** the sample it rests on (days, trades), and where one exists a confidence interval and the method that made it.
- **Nothing in an analysis looks ahead (rule 6).** A regime label, a volatility tercile or a z-score that feeds a strategy or a breakdown used for selection is computed from data before the decision only: expanding windows, filtered (never smoothed) regime probabilities, parameters fitted before *t* (the risk reference §11). Hindsight analyses (smoothed regimes, PELT breaks) are allowed only as labelled annotations on a chart.
- **Every trial counts (VAL-1).** The deflated Sharpe ratio and the probability of backtest overfitting are only honest if every configuration tried is known; so every trial is recorded, including a user's manual re-runs of a strategy family (§4).
- **Reproducible.** Every random procedure takes a seed that is stored with its output, with the library versions and the exact days used.

**Where each thing runs** (the risk reference's codes): **E** in the engine during the replay (needs the 1-second path); **R** in Rust at the end of every run and every trial (cheap, needed to rank sweeps), and again for every adjustment of a finished run (§3); **S** once per underlying and day, shared by every run, written by Rust's `registry_check` job as it registers each archived day (so it exists whether or not the replay store has a budget); **W** in the Python worker, **on its own after every run, sweep, walk-forward and adjustment** (PY-2), reading only the stored results and the S table, never the archive ([analytics-worker](analytics-worker.md)).

**The S table** is `/app/data/market/daily/<UNDERLYING>.parquet`, one row per trading day, and no clock time is invented for it; its session in force is the one of the underlying's exchange, from the exchange classifier (the platform's [architecture](../../plans/next/architecture.md) §2, PRJ-9):

| Column | Type | Meaning |
| --- | --- | --- |
| `date` | `date32` | the IST trading date |
| `spot_open`, `spot_close` | `i64` paise | the chain file's spot (SRC-6) at the day's first and last captured seconds inside the session in force (`market_sessions`) |
| `vix_open`, `vix_close` | `i64`, India VIX × 100 | from NIFTY's chain file (VIX's canonical source, the [simulator](simulator.md) §2) at its first and last captured seconds inside the session in force; null on a day without a NIFTY chain file |
| `realised_var_1s` | `f64` | the day's **realised variance**: the sum of squared 1-second log returns of the spot over the captured seconds inside the session, a return taken only between two consecutive captured seconds; unannualised, and an analysis states the convention it applies |
| `atm_iv_open`, `atm_iv_close` | `f64`, null when unknown | the **mean of the ATM call's and the ATM put's IV** (the simulator's §8) at the day's first and last captured seconds inside the session in force; null when either is unknown |

A day the archive does not hold has no row; a value that is unknown at its second is null, never carried from another second (rule 5). Causal regime labels are computed from these rows up to the day before (§6).

## 2. Every run, in Rust (E and R)

Written by `ssp-core`'s `metrics` module into the run's `metrics.json` (the base view) and a summary in the `runs` row ([data-model](../../plans/next/data-model.md)), and recomputed for every adjustment (§3). Definitions and formulas are the risk reference's §2–§5; this is the list the build must produce, each value with its sample size.

| Group | Metrics | Where |
| --- | --- | --- |
| **P&L** | gross P&L, the measured slippage (SIM-2) and the slippage percentage (SIM-3, applied after the run) as their own lines, charges by component, net P&L; P&L per day, per week, per month; P&L per lot traded | R |
| **The trades** | number of trades and of trading days, π; win rate; average win, average loss, payoff ratio; profit factor; expectancy per trade and per day; largest winning and losing trade; System Quality Number | R |
| **The days** | the largest profit and the largest loss of a day, with their dates; average day; share of winning days; the intraday worst point of each day (from the 1-second path) | E → R |
| **Drawdowns** | maximum drawdown in rupees (on rupee equity, never on compounded returns), its start, trough, recovery date and length in trading and calendar days; time under water; the five deepest episodes; intraday maximum drawdown from the 1-second path, beside the daily-close one | E → R |
| **Ratios** (need capital, ANA-7) | Sharpe (with π, A and Lo's correction), Sortino, Calmar, MAR, Omega at zero, gain-to-pain, recovery factor, Ulcer index and Ulcer performance index | R |
| **Inference** (all O(T), the validation reference §1–§2) | the t-statistic of mean daily P&L with Newey–West standard errors; the Sharpe ratio's standard error (Lo, and Mertens–Opdyke with skew and kurtosis); the probabilistic Sharpe ratio against zero; the minimum track record length; the win rate's binomial confidence interval; a seeded Monte Carlo of the trade sequence for the distribution of maximum drawdown and of the longest losing streak | R |
| **Tail** | historical VaR and expected shortfall of a day at 95% and 99%, Cornish–Fisher VaR, tail ratio, skew, excess kurtosis, Jarque–Bera | R |
| **Streaks** | longest winning and losing streaks of trades and of days; the runs test | R |
| **Trade quality** | MAE and MFE of every trade, the edge ratio, holding time | E → R |
| **Costs** | slippage and charges as a share of gross P&L; cost per trade | R |
| **Exposure** | Greeks of the book at each fill and at each day's end; daily P&L attributed to delta, gamma, theta, vega and a residual (§7). Not built: §13 | E → R |
| **Benchmark** | correlation of daily P&L with NIFTY's open-to-close return and with India VIX's change; beta (with the warning that a linear beta misleads for options, the risk reference §9) | R |

### `metrics.json`

Every value is `{ "value", "n", "unit" }` (plus `"ci": [lo, hi]` where one exists), `n` its sample on the basis named; a ratio that needs capital is `null` with `"needs": "capital"` when the run has none. **Headline** keys are the dashboard's tiles; a sweep's objective is chosen from the keys marked with a direction (no default, rule 7).

| Key | Unit | Basis (`n`) | Headline | Objective |
| --- | --- | --- | --- | --- |
| `gross_pnl`, `net_pnl` | paise | days | yes | maximise |
| `slippage_measured` | paise (SIM-2) | fills | no | no |
| `slippage_pct` | paise (SIM-3), null when unset | fills | no | no |
| `charges`, `charges_by_component` | paise; a map of component → paise | fills | no | no |
| `net_pnl_per_lot` | paise | lots traded | no | maximise |
| `pnl_by_week`, `pnl_by_month` | maps of period → paise | days | no | no |
| `trades` | count | trades | yes | no |
| `days_total`, `days_traded` | count | days | yes | no |
| `pi` | ratio, days traded ÷ days | days | yes | no |
| `win_rate` | ratio | trades | yes | maximise |
| `avg_win`, `avg_loss` | paise | winning, losing trades | yes | no |
| `payoff_ratio`, `profit_factor` | ratio | trades | no | maximise |
| `expectancy_trade`, `expectancy_day` | paise | trades, days | no | maximise |
| `largest_win_trade`, `largest_loss_trade` | paise | trades | no | no |
| `sqn` | number | trades | no | maximise |
| `best_day`, `worst_day` | paise, with `date` | days | yes | no |
| `avg_day`, `win_days_share` | paise; ratio | days; days traded | no | maximise |
| `intraday_worst` | paise, the lowest MTM of any day | seconds | no | no |
| `max_drawdown` | paise, a positive magnitude, with `episode`: `start` (null when it began with the run), `trough`, `recovery` (null if not recovered) | days | yes | minimise |
| `max_drawdown_trading_days`, `max_drawdown_calendar_days` | count, the deepest episode's, from its peak to its recovery; `censored: true` and counted to the last day when not recovered | days | yes | minimise |
| `time_under_water`, `drawdowns_top5` | ratio; a list | days | no | no |
| `intraday_max_drawdown` | paise, on the 1-second path net of each fill's charges and slippage percentage from that fill's second on, with each day's close on the walk, so it never reads below `max_drawdown`; unknown when a kept day's net is, or the run has no `path.parquet` | seconds | no | minimise |
| `sharpe` | number, annualised (§1) | days | yes | maximise |
| `sharpe_lo`, `sortino` | number, annualised | days | no | maximise |
| `calmar` | number | days | yes | maximise |
| `omega_0`, `gain_to_pain`, `recovery_factor`, `ulcer_performance` | number | days | no | maximise |
| `ulcer_index` | number | days | no | minimise |
| `t_stat_nw`, `sharpe_se_lo`, `sharpe_se_mo` | number | days | no | no |
| `psr_0` | ratio | days | yes | maximise |
| `min_trl` | days | days | yes | no |
| `win_rate_ci` | [lo, hi] | trades | no | no |
| `mc_max_drawdown_p50`, `mc_max_drawdown_p95`, `mc_loss_streak_p95` | paise; count | trades, with its seed | no | no |
| `var_95`, `var_99`, `es_95`, `es_99`, `cf_var_95` | paise | days | no | no |
| `tail_ratio`, `skew`, `excess_kurtosis`, `jarque_bera_p` | number | days | no | no |
| `streak_win_trades`, `streak_loss_trades`, `streak_win_days`, `streak_loss_days`, `runs_test_p` | count; number | trades; days | no | no |
| `edge_ratio`, `avg_holding_seconds` | number; seconds | trades | no | no |
| `cost_share_of_gross`, `cost_per_trade` | ratio; paise | fills; trades | no | no |
| `corr_index_oc`, `corr_vix_change`, `beta_index` | number | days | no | no |

MAR over the whole range is the Calmar ratio here (the range is the whole record), so it has no key of its own.

**`trades_dropped`** is a plain count beside those keys, and the one key that may be absent. A trial that ran under an embargo, which is every walk-forward trial, holds it: the trades its purge took out (§4, VAL-7, VAL-8), 0 when none. Every other run and trial has no such key. A kept tested trial from before it has none either, so absent means unknown, never 0 (rule 9).

**The thin slice** (build order A4) computes exactly: `gross_pnl`, `slippage_measured`, `slippage_pct`, `charges`, `net_pnl`, `trades`, `days_total`, `days_traded`, `pi`, `win_rate`, `avg_win`, `avg_loss`, `best_day`, `worst_day`, `max_drawdown`, `max_drawdown_trading_days`, `max_drawdown_calendar_days`. The rest arrive with step B7. As built (A4, `metrics`): a win is a trade whose net P&L is above zero, a loss below it, and a zero trade neither (counted in `trades` and `win_rate`'s base, in neither average); equity starts at 0 before the first session day, so a first-day loss is a drawdown; a value that rests on an unknown day or trade (rule 5) is `null` with its `n`; and the file's `labels` list carries "excl. brokerage", "charges from unverified rates", "slippage % not set" and SIM-3's "risk limits acted on P&L before the slippage percentage" when they apply.

## 3. Breakdowns and filters

Every breakdown is a table and a chart, each cell with its trade and day counts, and every one is also a filter on the trade list (http-api §4: the operator asked for trades "filtered day wise, like at DTE 0, 1, 2, 3, 4, 5, 6").

| Breakdown | Buckets | Notes |
| --- | --- | --- |
| **Days to expiry** | 0, 1, 2, 3, 4, 5, 6, 7+ (calendar days to the file's `expiry_date`, ENG-9) | DTE is computed per trade at entry; an expiry-day-only strategy shows one bucket |
| **Weekday** | Monday to Friday | NIFTY's expiry moved from Thursday to Tuesday in 2025, so weekday and DTE are confounded; the chart says so and offers DTE × weekday as a heatmap |
| **Month and year** | calendar months | the monthly P&L heatmap |
| **Time of day** | entry and exit in 15-minute buckets | |
| **Holding time** | minutes held, in buckets | |
| **Leg** | each leg of the strategy | which leg earns and which hedges |
| **India VIX** | the `vix_bucket` regime of §6: terciles from an **expanding** window ending the day before | never full-sample terciles (rule 6) |
| **Realised volatility** | the `realised_vol_tercile` regime of §6 | from the S table's `realised_var_1s` |
| **Trend** | the `trend` regime of §6 | |
| **Gap** | the `gap` regime of §6 | |
| **Expiry day** | expiry day or not | event days (an RBI policy day, the Budget) are the user's `excluded_dates`; an event calendar is not in v1 |
| **Regime** | the causal regime label of §6 | |

### Adjusting a finished run without running it again (ANA-6)

The operator decides some settings only after seeing a result, so they are applied to the stored trades, not inside the simulation: **the VIX condition** (above or below a value, at the entry or at the day's open), **the slippage percentage** (SIM-3), and likewise the DTE set, the weekdays, excluded dates and rule regimes. An intraday run trades every day its other rules allow and stores each day's DTE, weekday, VIX at its open and at its entry, and regime labels ([simulator](simulator.md) §10); the strategy's own filters and percentage are the run's **base view**, and every other setting the user applies is a row of `run_adjustments` with its `settings`.

- **The metrics of §2 are recomputed in Rust at once,** from the stored fills and daily rows, with the percentage moving each fill's premium against the trader and its charges recomputed (the simulator's §5). Nothing is simulated, so it is allowed while the market is open (the platform's PRJ-6).
- **The W analyses follow as an `analysis` job** on the view Rust writes ([analytics-worker](analytics-worker.md) §2–§3), after the close if the market is open.
- **Every setting applied is a trial** of the strategy's family (VAL-1, §4): choosing a VIX threshold after seeing which one looked best is a search like a sweep, and the deflated Sharpe ratio must count it. The adjustment's daily series is kept in the ledger like a sweep's trial.
- **The view shows what it removed:** the days each filter removed, by name, and the kept days' count beside every metric (ANA-2).
- **Days with no entry, and days a filter removed,** mean the same after the run as inside it (the [simulator](simulator.md) §10): a day with no entry is `no_trade`, a day whose first entry fails an entry-time filter is `filtered`, and both count as flat days in every ratio and as not traded in π.
- **It is exact for intraday strategies only,** because their days are independent; a BTST or positional strategy keeps its filters inside the run, and a changed filter there is a new run (the simulator's §1). The percentage never moves a decision inside the run, so a result read under one says that its risk limits acted on P&L before it.

## 4. Sweeps, walk-forward and the trial registry (VAL-1)

**A sweep** varies only the parameters a strategy declares ([strategy-spec](strategy-spec.md) §2): `kind: "grid"`, the Cartesian product of their sweep values, or `kind: "random"`, `samples` distinct combinations drawn with `seed`, each parameter uniform over its declared values; up to `SSP_MAX_TRIALS_PER_SWEEP` trials. **Every trial is a `runs` row of `kind = 'trial'`**, run inside the sweep job, writing its fills, daily table, trades and path (no equity curve and no events), its `run.json`, its `metrics.json` and its base view ([data-model](../../plans/next/data-model.md) §3), so an adjustment can be applied to a trial like any run. The objective a sweep ranks by is the user's choice from the keys of §2 that carry a direction; there is no default objective (rule 7). The result is a table, a heatmap over any two parameters, and a **stability view**: how the objective changes around the best cell, because an isolated peak on a flat plain is overfit and a plateau is not (the validation reference).

**A walk-forward** splits the range into consecutive windows of an in-sample length and an out-of-sample length, anchored (the in-sample grows) or rolling (it slides), each chosen by the user. In each window the sweep runs on the in-sample, the best trial by the chosen objective is frozen, and it runs on the out-of-sample. The output: the **stitched out-of-sample equity curve**, which is the walk-forward's result; the parameters chosen in each window (stable or jumping); the walk-forward efficiency (out-of-sample over in-sample performance, annualised alike); and every in-sample trial, recorded.

**Leakage across a split.** A positional or BTST trade that spans a window boundary would let in-sample information reach the out-of-sample. Every split is **purged** (an in-sample trade whose holding period reaches the out-of-sample is dropped) and followed by an **embargo** of at least the longest holding period, as López de Prado prescribes (the validation reference). An intraday strategy has nothing to purge, and the report says so.

**As built (B7).** The embargo is fixed when the walk-forward is asked for, before a window exists: `sweep::purge::longest_possible` over every trial's document, 0 for intraday, 1 for BTST and `entry_dte` less `exit_dte` for positional (calendar days, so never fewer than the sessions held), the longest of them kept as `split.embargo_sessions` and counted in sessions by `sweep::walk_forward::windows`. A range too short for it answers `422` like any split it cannot hold. A trial's hold longer than the embargo, in sample or tested, fails the job with `sweep::purge::check_embargo`'s message rather than reporting a leaky result. In a window, `run_trials` with `Extras.embargo` runs each trial of both waves, lists what `sweep::purge::purged` finds still open when the range ends, and runs that trial again with no entry from the first such decision on, so the trade leaves the trial's fills, trades, daily rows and metrics together, and the trial's numbers stay one simulation's. **A purge holds out everything entered at or after that first decision (VAL-8):** companion legs and later trades go with it, even those closed inside the range, because those decisions were made beside a position that is no longer there, and the strategy stands aside as a failed day filter does (SPEC-5): what is held keeps its risk and exits. It only removes data, so nothing can leak. Running again can leave an earlier trade open, so it repeats until nothing is. **A tested trade still open at its window's end goes the same way (VAL-7),** so a held strategy's stitched figures stay readable. Only a position open when the range ends goes: a trade whose expiry passed unsettled inside the window has no `holding_unclosed` event, stays unknown (rule 5), and leaves the stitched figures unknown. The count is the trades a trial entered less those it kept. The trial holds it as `trades_dropped` (§2) and carries the label `N trades held out from the first spanning trade's decision on` (a kept label ending `purged at the split` still reads), and the report's `walk_forward.*` items name `embargo_sessions`, `purge` and `trades_dropped`, the tested trials' total, null while a window is incomplete or a kept tested trial has no count.

**Combinatorially purged and symmetric cross-validation** splits the days into S groups and forms every combination of half of them as in-sample: CSCV gives the probability of backtest overfitting over a sweep's trials, and CPCV gives a distribution of out-of-sample paths rather than one (the validation reference). S is the user's (the request's `cpcv_groups`), an even number, bounded by the days available and at most 20.

**The trial registry.** Every run belongs to a **family**: one strategy, all its versions, over one exact date range and data mode, with every sweep, walk-forward and adjustment of it there (VAL-6). So a range one day different starts a new family, and overlapping ranges and walk-forward windows do not count each other: a known limit, which leaves the deflated Sharpe ratio less strict than VAL-1 intends, and which may be revisited after Stage B. Each trial records its day range. The registry counts the trials of the family and keeps each trial's daily P&L series, so that:

- the deflated Sharpe ratio uses the true number of trials N and the variance of the trials' Sharpe ratios;
- PBO is computed over one sweep's trials × days (one day set);
- a user's ten manual edits of a strategy count as ten trials, not one (the `family_trial_counts` table, [data-model](../../plans/next/data-model.md) §2), and so do ten adjustments applied to one run (§3, `run_adjustments.trial_id`).

**The hold-out** (VAL-3, built in step B7). A user may lock a date range of a strategy as its hold-out: a row of `holdouts` (the strategy, `from`, `to`, `locked_at`, `spent_at`, `spent_run_id`). While it is unspent, **any run, sweep or walk-forward of that strategy whose range touches it is refused with `409 holdout_locked`**. The user spends it once, with one run of a chosen version and settings over the locked range; `spent_at` and `spent_run_id` are written in the same transaction, and a second spend or a relock is refused, and no route unlocks one. A lock is refused too (`409 conflict`) while a run or sweep of the strategy over those dates has not ended. A result on a spent hold-out is labelled with the number of trials the strategy's ledger held before it, over every range (`family_trials_before`, [http-api](../../plans/next/http-api.md) §4).

## 5. Is it real: the validation suite

Each item's method, formula, inputs, thresholds and library are in the validation reference; this table is what the build must deliver, and where. **R** at the end of every run is §2's inference row; **R-sweep** is Rust at the end of every sweep or walk-forward (cheap over the trial ledger); **W** is the Python worker, automatically after every run, sweep, walk-forward and adjustment; a walk-forward's trials run in its own `walk_forward` job.

| Question | Analyses | Where |
| --- | --- | --- |
| **Is the mean daily P&L different from zero?** | t-test with Newey–West standard errors (R); Wilcoxon signed-rank and the binomial test of the win rate (R, not built: §13); a sign-flip or block permutation test (W) | R, W |
| **How sure is the Sharpe ratio?** | Lo's and Mertens–Opdyke's standard errors, the probabilistic Sharpe ratio (PSR) against zero and against the user's benchmark (not built: §13), the minimum track record length (MinTRL) | R |
| **Is the best of many trials real?** | the deflated Sharpe ratio (DSR) with the family's effective N and the variance of its trials' Sharpe ratios; the minimum backtest length; the haircut Sharpe ratio (Harvey and Liu) under Bonferroni, Holm and BHY; the t-statistic hurdle of Harvey, Liu and Zhu (t > 3.0) | R-sweep |
| **Which of many configurations beat a benchmark?** | Holm, Benjamini–Hochberg and Benjamini–Hochberg–Yekutieli adjusted p-values (R-sweep); White's reality check, Hansen's SPA, Romano–Wolf's StepM and the model confidence set over the trials (W, `arch`) | R-sweep, W |
| **Is one configuration's Sharpe really above another's?** | the Ledoit–Wolf test of a difference in Sharpe ratios (written directly) | W |
| **Is the sweep overfit?** | PBO by CSCV over the trials × sessions matrix, the degradation from in-sample to out-of-sample, the probability of an out-of-sample loss, the plateau and neighbour robustness of the best cell (R-sweep) | R-sweep |
| **Is it better than chance timing?** | **later, not in v1:** a random-entry null (many strategies with the same number of trades, holding times and days, entered at random seconds) and a noise test (the run repeated on prices with small seeded perturbations) both need new engine jobs and are deferred. Permuting the spot is not offered: it breaks the option chain's consistency (the validation reference) | later |
| **What range of outcomes is plausible?** | stationary or circular block bootstrap confidence intervals (Politis–Romano, block length by Politis–White as `arch` computes it) for every headline metric of §2 (W); Monte Carlo over the trade sequence, reshuffled and resampled with replacement, for maximum drawdown, longest losing streak, final P&L and the risk of ruin, shown as a fan chart (R for the run's own, W for the fan chart and many paths) | R, W |
| **Does it hold out of sample?** | walk-forward and CPCV (§4) and the locked hold-out (VAL-3) | the `walk_forward` job, R-sweep |

**R-sweep as built** (`ssp-core::validation`, at the end of `Sweeper::ended`; [http-api](../../plans/next/http-api.md) §5 and [data-model](../../plans/next/data-model.md) §3 name its file and fields). A sweep is one scope; a walk-forward is one scope per window, over that window's in-sample trials and the family of its range. **Every trial counts:** a figure over the family reads every `trial_ledger` series of the family, and N is `family_trial_counts`, or the series listed if there are more, so N̂ never sits below the rows V and ρ̄ use; a figure that needs a trial with an unknown day, a series gone or no value for the objective is unknown with the reason, never worked over the survivors, and each figure carries its total and left-out counts. Builder's choices, recorded here: the Sharpe ratio is **of P&L, with no risk-free deduction** (`sharpe_basis`), because a trial's ledger holds only its daily series and a family's trials may carry different capital, so it reads higher than `sharpe` where a rate is in force; a day absent from one trial is left out of all of them and counted; V is the sample variance (divisor N − 1); N̂ is the reference's A.3 unclamped, and the backtest length uses it; each trial's p-value is one-sided from `t_stat_nw`, the haircut's is min(1, 2·P(t_{T−1} > SR̂·√T)), which is Harvey and Liu's two-sided p for a trial ahead of zero and 1 for a loser, so in both figures a loser ranks behind the best and never eases its correction, and the hurdle reads `t_stat_nw`; S is the request's `cpcv_groups`, at most 20, else the paper's 16; a job's stop ends a long CSCV at its next combination, and nothing is written for it; CSCV's metric is the Sharpe ratio, a tied rank is the average, and S groups differ by a session at most (`even_groups`, numpy's `array_split`), since the reference's T / S rows need not divide; a neighbour is any tried cell within one step in every parameter, diagonals included. **CPCV** (`cpcv_paths`) runs on CSCV's own groups and splits, N = S and k = S / 2: each split's best in-sample trial, by Sharpe ratio, is carried to its test groups, the pieces join φ = k·C(N, k)/N paths by `sweep::groups::path_ids`, and each path's Sharpe ratio is taken over all its sessions; the figure is their count, median, sample deviation and the share below 0. **What is purged:** the daily series holds sessions, not trades, so it can drop whole sessions but never one trade, and `sweep::purge` needs trade spans it does not have. An intraday strategy's trades close in their session, so nothing crosses a group's edge: nothing to purge, and an embargo of 0. A strategy that carries a position has no paths (`carries_positions`) until a split can read its trades. **PBO keeps showing for it, marked unpurged (VAL-9):** its CSCV stays as the paper has it, each `validation.json` scope holds `carries_positions`, true for a BTST or positional strategy, and the sweep page says so beside PBO and beside degradation and the probability of an out-of-sample loss, which read the same combinations (builder's choice, rule 17). The worker's `pbo.probability` item and PBO's figures carry the same note ([analytics-worker](analytics-worker.md) §4). A file from before the key shows no note either way (rule 9), and an unknown figure has nothing to mark. **A trial that never traded has a Sharpe ratio of 0 (VAL-5)**, its t 0 and its one-sided p 0.5; it stays in N, in V and in every figure over all the trials, and a half with no trade reads the same in PBO, a tied rank being the average. It has no correlation, so N̂ takes ρ̄ from the trials that vary and M from them all; with fewer than two that vary, nothing shrinks the count and N̂ = M. With no value for the objective it is not scored, as the job's own best is not, so it is not the best and not a neighbour. `flat_trials` counts them. One amount other than zero on every session is not VAL-5's 0/0, and stays unknown (`constant_series`).

**Thresholds are quoted as the papers give them,** never rounded into folklore: PSR and DSR above 0.95; t above 3.0 for a newly discovered strategy (Harvey, Liu and Zhu); the PBO paper's own rejection threshold, with the reminder that PBO = 0.5 means "no better than choosing at random", not "acceptable" (the validation reference). The dashboard shows the number and the threshold; it never says a strategy "passed".

## 6. Risk, volatility and regimes (W and S)

| Analysis | What the build delivers | Look-ahead rule |
| --- | --- | --- |
| **Distribution** | histogram with a normal overlay, QQ plot, Shapiro–Wilk and Anderson–Darling on active days | none (descriptive) |
| **Serial dependence** | ACF and PACF of daily P&L, Ljung–Box | none |
| **Stability** | rolling mean and Sharpe, ADF and KPSS, CUSUM of the residuals | none |
| **Volatility clustering** | ARCH-LM and Ljung–Box on squared returns, of the strategy's daily P&L and of the underlying; GARCH(1,1), GJR and EGARCH conditional volatility of the underlying, fitted on data before each day when used for conditioning | fits used for a filter or a breakdown end before the day they label |
| **Realised volatility** | per underlying and day, the S table's realised variance of 1-second log returns; the build measures the signature plot once on this archive (Rust, from the 1-second spot) to show how much microstructure noise 1-second sampling carries, and records it in the build log (not built: §13); HAR-RV forecasts | each day's value is known only after its close |
| **Vol conditioning** | P&L by forecast-volatility tercile; what a volatility-targeted size would have made | the forecast for a day uses data before it |
| **Regimes** | rule regimes (VIX, trend, realised-vol terciles, gaps, expiry and event days) in R; Markov switching (Hamilton) and Gaussian HMM in W, using **filtered** probabilities from parameters fitted before the day; BOCPD (written directly) for causal breaks; PELT and binary segmentation only as hindsight annotations | smoothed probabilities and hindsight breaks never label a day used for selection |
| **Conditional performance** | every §2 headline metric per regime, with counts | as above |

**The rule regimes, exactly.** Each label is computed from data available at or before the day's first entry second, with boundaries from sessions **before** the day; with fewer sessions than the minimum, the label is unknown and a filter on it does not keep the day (rule 5). The windows are build choices, stated with every result.

| Regime | Input | Boundaries | Labels |
| --- | --- | --- | --- |
| `vix_bucket` | India VIX at the day's first entry second (`vix_entry`, NIFTY's chain file) | the terciles of the S table's NIFTY `vix_close` over every session before the day, at least 20: q₁ the ⌈n/3⌉-th smallest, q₂ the ⌈2n/3⌉-th smallest (nearest rank) | `low` (≤ q₁), `mid`, `high` (> q₂) |
| `realised_vol_tercile` | the previous session's `realised_var_1s` of the strategy's underlying | its terciles over every session before the day, at least 20, as above | `low`, `mid`, `high` |
| `trend` | the previous session's `spot_close` | the mean of `spot_close` over the 20 sessions before the day (needs 20) | `up` (above), `down` (below), `flat` (equal) |
| `gap` (a breakdown, not a filter) | (the day's `spot_open` − the previous `spot_close`) ÷ the previous `spot_close` | the terciles of that signed gap over every session before the day, at least 20 | `down`, `flat`, `up` |

## 7. Options analytics (E and S)

- **IV and Greeks** per option at each second a position needs them, by `ssp-core::greeks` (ENG-7): Black-76 through the `blackscholes` crate, the forward from put-call parity in the same frame at the strike where |C − P| is smallest, time to expiry in calendar time from the frame's own timestamp (ENG-9), the rate the RBI repo rate in force that day in `risk_free_rates` (ENG-8). A missing bid or ask, or a price below intrinsic, leaves IV unknown (rule 5). vollib is the test reference (the risk reference §8).
- **Greeks P&L attribution** per day: delta, gamma, theta and vega contributions and the residual, so a short straddle shows whether it earned from theta or lost to gamma. Not built: §13.
- **IV against realised volatility** (the variance risk premium) and **IV rank and percentile** (India VIX and the ATM IV), for evaluation only, never a signal computed with future data.
- **The smile within one expiry:** risk reversal, butterfly and slope at each day's chosen times. No term structure: the archive holds one expiry per index per day. Not built: §13.

## 8. Sizing (R and W)

Kelly's fraction from the trade outcomes (discrete) and from the daily return series (continuous), half and quarter Kelly, Vince's optimal f, and the risk of ruin from the Monte Carlo of §5 at each fraction, shown as a growth-against-fraction curve. These are guidance beside the result, never a default size (rule 7), with the warning the risk reference §4 gives about fat tails and estimation error.

## 9. Outputs

- **`metrics.json`** per run and per trial (§2), and the `runs` row's summary.
- **An analysis** ([data-model](../../plans/next/data-model.md) §3; its folder and process, [analytics-worker](analytics-worker.md) §6): `report.json`, in which every item is `{ "value", "n", "ci": [lo, hi] | null, "method", "params", "seed" | null, "unit" }`; tables as Parquet; figures as **Plotly figure specifications** (`figures/<name>.json`) that the dashboard draws (ANA-3).
- **The figures** the build delivers: equity and underwater curves (rupees, and percent of capital when set); daily P&L calendar heatmap; monthly heatmap; return histogram with normal overlay; QQ; rolling Sharpe and volatility; ACF and PACF; MAE against MFE; DTE, weekday, time-of-day and leg bars; DTE × weekday heatmap; regime-shaded equity; Greeks attribution stack (not built: §13); cost waterfall; Monte Carlo fan chart; bootstrap distributions with intervals; sweep heatmap and stability view; walk-forward stitched equity and parameter path; PBO's logit histogram and the IS-against-OOS scatter; growth against Kelly fraction.
- **The reproducibility record** in every report: the strategy version, the days used, the fill model, the capital, the `risk_free_rates` rows used, each seed, and the versions of `ssp-core` and of each Python library.

## 10. Budgets, to be measured

Targets, `-unverified` until measured on `beonedge` (rule 19): §2's metrics add under 5% to a run's time; a run's W analysis over 70 days completes in under 30 seconds on one core; the validation suite on a 1,000-trial sweep over 70 days completes in under two minutes on the worker's 1.5 cores; a 10,000-path Monte Carlo of a 500-trade run in under five seconds. What was measured on `falcon` is in [analytics-worker](analytics-worker.md) §7; `beonedge` has measured none of them.

## 11. Libraries

Pinned in the `ssp-worker` image, each version checked when the image is built: numpy, scipy, polars, pyarrow, statsmodels, arch, hmmlearn, ruptures, plotly. quantstats and empyrical are **not** used for fixed-lot runs, because they compound returns (the risk reference §1); where their formula is right, the analysis calls it on the right series, or implements it directly. **No maintained library implements PSR, DSR, MinTRL, the minimum backtest length, PBO by CSCV, the haircut Sharpe, the Ledoit–Wolf Sharpe-difference test or BOCPD** (the validation and risk references): the first six are written in Rust (`ssp-core`'s `metrics` and `validation`), the last two in `python/ssp_worker/` (`comparison.py`, `bocpd.py`), each tested against its paper's worked example (the DSR example reproduces SR₀ ≈ 0.1132 and DSR ≈ 0.9004). On the Rust side the distributions are written directly, in `metrics::stats::distribution`, and no statistics crate is used, whatever the validation reference suggests.

## 12. Tests that must exist

- **Every statistic against a reference:** on fixed series stored in `tests/fixtures/`, each metric of §2 matches an independent implementation (the library named in the reference, or the paper's worked example) within a stated tolerance; Rust's §2 metrics and the Python worker's agree on the same series.
- **Look-ahead:** a regime label, a tercile or a forecast for day *d* is unchanged when every day after *d* is deleted.
- **Determinism:** the same inputs and seeds give the same report, byte for byte.
- **The trial count:** a sweep of k trials, m manual runs and j adjustments applied raise the family's N by k + m + j, and DSR uses it.
- **Adjustments:** a view's metrics equal those of the same filters and percentage worked out by hand on the fixture's trades; applying identical settings twice adds no trial.
- **Purging:** a trade crossing a walk-forward boundary is purged, and the embargo holds.
- **The hold-out:** a run, sweep or walk-forward touching a locked, unspent range is refused with `409 holdout_locked`; spending it twice, unlocking or relocking is refused.
- **Formulas:** Sharpe, Sortino and Calmar on a fixed series equal the §1 formulas worked by hand, with and without a rate in force, and A from the series' own calendar.
- **Regimes:** each rule regime's label on a fixture series equals the §6 definition worked by hand, unknown below its minimum history, and unchanged when later days are deleted.
- **Sweeps:** a random sweep with the same seed draws the same combinations; a sweep naming an undeclared parameter is refused.

## 13. What is not built

Each of these is named above, and nothing computes it today:

- **The Greeks of the book and the P&L attribution** (§2's exposure row, §7, the attribution stack of §9): a run records no Greeks, so a view holds none and the worker has nothing to draw.
- **The smile within one expiry** (§7): a view holds no chain.
- **The Wilcoxon signed-rank test and the binomial test of the win rate** (§5). The t-statistic and the permutation test answer the same question, and `win_rate_ci` gives the win rate's interval.
- **The probabilistic Sharpe ratio against the user's benchmark** (§5): `psr_0` is against zero, and a run names no benchmark.
- **The signature plot** (§6), which was to be measured once on this archive.
- **The random-entry null and the noise test** (§5), deferred from the start.
- **The budgets on `beonedge`** (§10): measured on `falcon` only.

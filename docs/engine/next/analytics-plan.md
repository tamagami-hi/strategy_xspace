# Analytics: a plan

**Status: decided 2026-10-29 (ANA-1 to ANA-7, VAL-1 to VAL-3, PY-1, PY-2), and revised the same day for the operator's second round: results are adjusted without a rerun (§3), capital is entered per run and margin comes later (§1), and the Python analyses run on their own after every run ([analytics-worker](analytics-worker.md)). Not built.** What every run reports, what a user can ask for, how a sweep and a walk-forward are run and recorded, and how the platform tells a real edge from a lucky one. It rests on two researched references, which hold the formulas, the sources and the library calls: [validation and overfitting](../reference/validation-and-overfitting.md) and [returns, risk, volatility and regimes](../reference/return-risk-and-regime-analytics.md) (written "the validation reference" and "the risk reference" below). Where this plan and a reference differ on a formula, the reference is corrected or this plan is, in the same change (rule 20).

## 1. What the analytics answer, and the principles

A user fine-tuning a strategy asks five questions, and every analysis here answers one of them:

1. **What happened?** P&L, trades, costs, drawdowns, the best and worst days (§2).
2. **Where does it work?** By days to expiry, weekday, time of day, leg, volatility and regime (§3, §6).
3. **Is it real?** Hypothesis tests, out-of-sample results, the deflated Sharpe ratio, the probability of backtest overfitting, multiple-testing corrections (§4, §5).
4. **What could happen next?** Bootstrap intervals, Monte Carlo paths of drawdown and ruin, behaviour in volatility clusters (§5, §6).
5. **How big should it trade?** Kelly and its fractions, risk of ruin (§8).

**Principles, each from the references:**

- **Rupees first.** Every run reports P&L in rupees, which needs no assumption. A ratio of returns needs a capital base, and that is the capital entered for the run (ANA-7), fixed, never compounded; a run without one shows rupee metrics only and "needs capital" beside each ratio (the risk reference §1). With a fixed capital, the Sharpe, Sortino and Calmar ratios do not depend on the figure entered (both halves scale with it); return percentages, drawdown percentages and Kelly's fraction do. **Return on the margin the positions actually blocked** is a later feature of its own (ANA-7): it needs the exchanges' daily SPAN files, which the archive does not hold, so nothing here is labelled "return on margin".
- **The history is short, and every result says so.** The archive holds 55–68 sessions per source. At T = 68, a probabilistic Sharpe ratio of 0.95 against zero needs an annualised Sharpe of about 3.2 under normal returns; an annualised 2 needs about 171 sessions (about 219 with skew −2 and kurtosis 10) (the validation reference). Every p-value and ratio is shown beside the **minimum track record length** it would need, and a result whose sample is shorter is labelled "track record too short", not hidden.
- **No trade is zero; no data is a gap.** A session the strategy did not trade counts as P&L 0; a session missing from the archive for that source is excluded from every series and test, never filled (rule 5).
- **Annualisation and the risk-free rate are configured, never defaulted** (rule 7): the sessions per year come from the archive's calendar; the risk-free rate is the repo rate in force each day in the admin's `risk_free_rates` (ENG-8), as a daily rate over the sessions per year, and a Sharpe ratio over days with no rate in force is labelled "Sharpe of P&L".
- **Flat days are counted, and said.** An intraday option strategy trades on some days only. Every ratio is computed over all session days in the range, with zero on days it did not trade, and shows **π, the share of days traded**, beside it; a ratio over active days only is labelled so and never annualised by √252 (the risk reference §1: active-day Sharpe × √252 overstates by 1/√π, about 2.2× for an expiry-day strategy).
- **Annualisation is honest.** A, the sessions per year, comes from the archive's own calendar; the Sharpe ratio is also shown with Lo's autocorrelation correction (the risk reference §1, Lo 2002 eq. 20).
- **Every number carries its evidence (ANA-2):** the sample it rests on (days, trades), and where one exists a confidence interval and the method that made it.
- **Nothing in an analysis looks ahead (rule 6).** A regime label, a volatility tercile or a z-score that feeds a strategy or a breakdown used for selection is computed from data before the decision only: expanding windows, filtered (never smoothed) regime probabilities, parameters fitted before *t* (the risk reference §11). Hindsight analyses (smoothed regimes, PELT breaks) are allowed only as labelled annotations on a chart.
- **Every trial counts (VAL-1).** The deflated Sharpe ratio and the probability of backtest overfitting are only honest if every configuration tried is known; so every trial is recorded, including a user's manual re-runs of a strategy family (§4).
- **Reproducible.** Every random procedure takes a seed that is stored with its output, with the library versions and the exact days used.

**Where each thing runs** (the risk reference's codes): **E** in the engine during the replay (needs the 1-second path); **R** in Rust at the end of every run and every trial (cheap, needed to rank sweeps), and again for every adjustment of a finished run (§3); **S** once per underlying and day, shared by every run, written by Rust during `transcode`; **W** in the Python worker, **on its own after every run, sweep, walk-forward and adjustment** (PY-2), reading only the stored results and the S table, never the archive ([analytics-worker](analytics-worker.md)).

**The S table** is `/app/data/market/daily/<UNDERLYING>.parquet`, one row per trading day, and no clock time is invented for it:

| Column | Type | Meaning |
| --- | --- | --- |
| `date` | `date32` | the IST trading date |
| `spot_open`, `spot_close` | `i64` paise | the chain file's spot (SRC-6) at the day's first and last captured seconds inside the session in force (`market_sessions`) |
| `vix_open`, `vix_close` | `i64`, India VIX × 100 | at the same two seconds |
| `realised_vol` | `f64` | the day's **realised variance of 1-second log returns** of the spot inside the session, unannualised; how it is annualised (calendar or trading time) is not decided, so the table holds the raw sum and an analysis states the convention it applies |
| `atm_iv_open`, `atm_iv_close` | `f64`, null when unknown | the ATM option's IV (the simulator's §8) at the day's first and last captured seconds inside the session in force |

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
| **Exposure** | Greeks of the book at each fill and at each day's end; daily P&L attributed to delta, gamma, theta, vega and a residual (§7) | E → R |
| **Benchmark** | correlation of daily P&L with NIFTY's open-to-close return and with India VIX's change; beta (with the warning that a linear beta misleads for options, the risk reference §9) | R |

A run of the thin slice (build order A4) computes the first, second, third and fourth rows; the rest arrive with step B7.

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
| **India VIX** | terciles from an **expanding** window ending the day before | never full-sample terciles (rule 6) |
| **Realised volatility** | terciles of the S table's `realised_vol`, expanding | from the S table |
| **Trend** | above or below a moving average of the underlying, as of the day before | |
| **Gap** | the open's gap from the previous close: up, flat, down | |
| **Expiry and event days** | expiry day or not; the admin's event calendar (RBI policy, the Union Budget, results days), if entered | the event calendar is an admin table, optional (a build choice) |
| **Regime** | the causal regime label of §6 | |

### Adjusting a finished run without running it again (ANA-6)

The operator decides some settings only after seeing a result, so they are applied to the stored trades, not inside the simulation: **the VIX condition** (above or below a value, at the entry or at the day's open), **the slippage percentage** (SIM-3), and likewise the DTE set, the weekdays, excluded dates and rule regimes. An intraday run trades every day its other rules allow and stores each day's DTE, weekday, VIX at its open and at its entry, and regime labels ([simulator](simulator.md) §10); the strategy's own filters and percentage are the run's **base view**, and every other setting the user applies is a row of `run_adjustments` with its `settings`.

- **The metrics of §2 are recomputed in Rust at once,** from the stored fills and daily rows, with the percentage moving each fill's premium against the trader and its charges recomputed (the simulator's §5). Nothing is simulated, so it is allowed while the market is open (the platform's PRJ-6).
- **The W analyses follow as an `analysis` job** on the view Rust writes ([analytics-worker](analytics-worker.md) §2–§3), after the close if the market is open.
- **Every setting applied is a trial** of the strategy's family (VAL-1, §4): choosing a VIX threshold after seeing which one looked best is a search like a sweep, and the deflated Sharpe ratio must count it. The adjustment's daily series is kept in the ledger like a sweep's trial.
- **The view shows what it removed:** the days each filter removed, by name, and the kept days' count beside every metric (ANA-2).
- **It is exact for intraday strategies only,** because their days are independent; a BTST or positional strategy keeps its filters inside the run, and a changed filter there is a new run (the simulator's §1). The percentage never moves a decision inside the run, so a result read under one says that its risk limits acted on P&L before it.

## 4. Sweeps, walk-forward and the trial registry (VAL-1)

**A sweep** varies the numbers a strategy marks as parameters ([strategy-spec](strategy-spec.md) §2): a grid or a random sample over their ranges, up to `SSP_MAX_TRIALS_PER_SWEEP`. Every trial is a full run whose `daily.parquet` and metrics are kept ([data-model](../../plans/next/data-model.md) §3). The objective a sweep ranks by is the user's choice from the per-run metrics; there is no default objective (rule 7). The result is a table, a heatmap over any two parameters, and a **stability view**: how the objective changes around the best cell, because an isolated peak on a flat plain is overfit and a plateau is not (the validation reference).

**A walk-forward** splits the range into consecutive windows of an in-sample length and an out-of-sample length, anchored (the in-sample grows) or rolling (it slides), each chosen by the user. In each window the sweep runs on the in-sample, the best trial by the chosen objective is frozen, and it runs on the out-of-sample. The output: the **stitched out-of-sample equity curve**, which is the walk-forward's result; the parameters chosen in each window (stable or jumping); the walk-forward efficiency (out-of-sample over in-sample performance, annualised alike); and every in-sample trial, recorded.

**Leakage across a split.** A positional or BTST trade that spans a window boundary would let in-sample information reach the out-of-sample. Every split is **purged** (an in-sample trade whose holding period reaches the out-of-sample is dropped) and followed by an **embargo** of at least the longest holding period, as López de Prado prescribes (the validation reference). An intraday strategy has nothing to purge, and the report says so.

**Combinatorially purged and symmetric cross-validation** splits the days into S groups and forms every combination of half of them as in-sample: CSCV gives the probability of backtest overfitting over a sweep's trials, and CPCV gives a distribution of out-of-sample paths rather than one (the validation reference). S is the user's, an even number, bounded by the days available.

**The trial registry.** Every run belongs to a **family**: one strategy (all its versions) over one data range, plus every sweep and walk-forward of it. The registry counts the trials of the family and keeps each trial's daily P&L series, so that:

- the deflated Sharpe ratio uses the true number of trials N and the variance of the trials' Sharpe ratios;
- PBO is computed over the full matrix of trials × days;
- a user's ten manual edits of a strategy count as ten trials, not one (the `strategy_trial_counts` table, [data-model](../../plans/next/data-model.md) §2), and so do ten adjustments applied to one run (§3, `run_adjustments.trial_id`).

**The hold-out.** A user may lock the most recent part of a family's range as a hold-out. Nothing (a sweep, a walk-forward, a manual run) may touch it until the user spends it, once, on a final configuration; the spend is recorded and the hold-out cannot be reset. A result on a spent hold-out is labelled with the number of times the family was tried before it.

## 5. Is it real: the validation suite

Each item's method, formula, inputs, thresholds and library are in the validation reference; this table is what the build must deliver, and where. **R** at the end of every run is §2's inference row; **R-sweep** is Rust at the end of every sweep or walk-forward (cheap over the trial ledger); **W** is the Python worker, automatically after every run, sweep, walk-forward and adjustment; **engine jobs** are new trials the `sweep` module runs in `ssp-app`.

| Question | Analyses | Where |
| --- | --- | --- |
| **Is the mean daily P&L different from zero?** | t-test with Newey–West standard errors (R); Wilcoxon signed-rank and the binomial test of the win rate (R); a sign-flip or block permutation test (W) | R, W |
| **How sure is the Sharpe ratio?** | Lo's and Mertens–Opdyke's standard errors, the probabilistic Sharpe ratio (PSR) against zero and against the user's benchmark, the minimum track record length (MinTRL) | R |
| **Is the best of many trials real?** | the deflated Sharpe ratio (DSR) with the family's effective N and the variance of its trials' Sharpe ratios; the minimum backtest length; the haircut Sharpe ratio (Harvey and Liu) under Bonferroni, Holm and BHY; the t-statistic hurdle of Harvey, Liu and Zhu (t > 3.0) | R-sweep |
| **Which of many configurations beat a benchmark?** | Holm, Benjamini–Hochberg and Benjamini–Hochberg–Yekutieli adjusted p-values (R-sweep); White's reality check, Hansen's SPA, Romano–Wolf's StepM and the model confidence set over the trials (W, `arch`) | R-sweep, W |
| **Is one configuration's Sharpe really above another's?** | the Ledoit–Wolf test of a difference in Sharpe ratios (written directly) | W |
| **Is the sweep overfit?** | PBO by CSCV over the trials × sessions matrix, the degradation from in-sample to out-of-sample, the probability of an out-of-sample loss, the plateau and neighbour robustness of the best cell (R-sweep); a noise test, the run repeated on prices with small seeded perturbations (engine jobs) | R-sweep, engine jobs |
| **Is it better than chance timing?** | a random-entry null: many strategies with the same number of trades, holding times and days, entered at random seconds on the same data; the run's percentile among them (engine jobs). Permuting the spot is not offered: it breaks the option chain's consistency (the validation reference) | engine jobs |
| **What range of outcomes is plausible?** | stationary or circular block bootstrap confidence intervals (Politis–Romano, block length by Politis–White as `arch` computes it) for every headline metric of §2 (W); Monte Carlo over the trade sequence, reshuffled and resampled with replacement, for maximum drawdown, longest losing streak, final P&L and the risk of ruin, shown as a fan chart (R for the run's own, W for the fan chart and many paths) | R, W |
| **Does it hold out of sample?** | walk-forward and CPCV (§4) and the locked hold-out (VAL-3) | engine jobs, R-sweep |

**Thresholds are quoted as the papers give them,** never rounded into folklore: PSR and DSR above 0.95; t above 3.0 for a newly discovered strategy (Harvey, Liu and Zhu); the PBO paper's own rejection threshold, with the reminder that PBO = 0.5 means "no better than choosing at random", not "acceptable" (the validation reference). The dashboard shows the number and the threshold; it never says a strategy "passed".

## 6. Risk, volatility and regimes (W and S)

| Analysis | What the build delivers | Look-ahead rule |
| --- | --- | --- |
| **Distribution** | histogram with a normal overlay, QQ plot, Shapiro–Wilk and Anderson–Darling on active days | none (descriptive) |
| **Serial dependence** | ACF and PACF of daily P&L, Ljung–Box | none |
| **Stability** | rolling mean and Sharpe, ADF and KPSS, CUSUM of the residuals | none |
| **Volatility clustering** | ARCH-LM and Ljung–Box on squared returns, of the strategy's daily P&L and of the underlying; GARCH(1,1), GJR and EGARCH conditional volatility of the underlying, fitted on data before each day when used for conditioning | fits used for a filter or a breakdown end before the day they label |
| **Realised volatility** | per underlying and day, the S table's realised variance of 1-second log returns; the build measures the signature plot once on this archive (Rust, from the 1-second spot) to show how much microstructure noise 1-second sampling carries, and records it in the build log; HAR-RV forecasts | each day's value is known only after its close |
| **Vol conditioning** | P&L by forecast-volatility tercile; what a volatility-targeted size would have made | the forecast for a day uses data before it |
| **Regimes** | rule regimes (VIX, trend, realised-vol terciles, gaps, expiry and event days) in R; Markov switching (Hamilton) and Gaussian HMM in W, using **filtered** probabilities from parameters fitted before the day; BOCPD (written directly) for causal breaks; PELT and binary segmentation only as hindsight annotations | smoothed probabilities and hindsight breaks never label a day used for selection |
| **Conditional performance** | every §2 headline metric per regime, with counts | as above |

## 7. Options analytics (E and S)

- **IV and Greeks** per option at each second a position needs them, by `ssp-core::greeks` (ENG-7): Black-76 through the `blackscholes` crate, the forward from put-call parity in the same frame at the strike where |C − P| is smallest, time to expiry in calendar time from the frame's own timestamp (ENG-9), the rate the RBI repo rate in force that day in `risk_free_rates` (ENG-8). A missing bid or ask, or a price below intrinsic, leaves IV unknown (rule 5). vollib is the test reference (the risk reference §8).
- **Greeks P&L attribution** per day: delta, gamma, theta and vega contributions and the residual, so a short straddle shows whether it earned from theta or lost to gamma.
- **IV against realised volatility** (the variance risk premium) and **IV rank and percentile** (India VIX and the ATM IV), for evaluation only, never a signal computed with future data.
- **The smile within one expiry:** risk reversal, butterfly and slope at each day's chosen times. No term structure: the archive holds one expiry per index per day.

## 8. Sizing (R and W)

Kelly's fraction from the trade outcomes (discrete) and from the daily return series (continuous), half and quarter Kelly, Vince's optimal f, and the risk of ruin from the Monte Carlo of §5 at each fraction, shown as a growth-against-fraction curve. These are guidance beside the result, never a default size (rule 7), with the warning the risk reference §4 gives about fat tails and estimation error.

## 9. Outputs

- **`metrics.json`** per run and per trial (§2), and the `runs` row's summary.
- **An analysis** ([data-model](../../plans/next/data-model.md) §3; its folder and process, [analytics-worker](analytics-worker.md) §6): `report.json`, in which every item is `{ "value", "n", "ci": [lo, hi] | null, "method", "params", "seed" | null, "unit" }`; tables as Parquet; figures as **Plotly figure specifications** (`figures/<name>.json`) that the dashboard draws (ANA-3).
- **The figures** the build delivers: equity and underwater curves (rupees, and percent of capital when set); daily P&L calendar heatmap; monthly heatmap; return histogram with normal overlay; QQ; rolling Sharpe and volatility; ACF and PACF; MAE against MFE; DTE, weekday, time-of-day and leg bars; DTE × weekday heatmap; regime-shaded equity; Greeks attribution stack; cost waterfall; Monte Carlo fan chart; bootstrap distributions with intervals; sweep heatmap and stability view; walk-forward stitched equity and parameter path; PBO's logit histogram and the IS-against-OOS scatter; growth against Kelly fraction.
- **The reproducibility record** in every report: the strategy version, the days used, the fill model, the capital, each seed, and the versions of `ssp-core` and of each Python library.

## 10. Budgets, to be measured

Targets, `-unverified` until measured on `beonedge` (rule 19): §2's metrics add under 5% to a run's time; the validation suite on a 1,000-trial sweep over 70 days completes in under two minutes on the worker's 1.5 cores; a 10,000-path Monte Carlo of a 500-trade run in under five seconds.

## 11. Libraries

Pinned in the `ssp-worker` image, each version checked when the image is built: numpy, scipy, pandas or polars, pyarrow, statsmodels, arch, hmmlearn, ruptures, plotly. quantstats and empyrical are **not** used for fixed-lot runs, because they compound returns (the risk reference §1); where their formula is right, the analysis calls it on the right series, or implements it directly. **No maintained library implements PSR, DSR, MinTRL, the minimum backtest length, PBO by CSCV, the haircut Sharpe, the Ledoit–Wolf Sharpe-difference test or BOCPD** (the validation and risk references): the first six are written in Rust (`ssp-core`'s `metrics` and `sweep`), the last two in `python/ssp_worker/analyses/`, each tested against its paper's worked example (the DSR example reproduces SR₀ ≈ 0.1132 and DSR ≈ 0.9004). On the Rust side, `statrs` provides the distributions (the validation reference).

## 12. Tests that must exist

- **Every statistic against a reference:** on fixed series stored in `tests/fixtures/`, each metric of §2 matches an independent implementation (the library named in the reference, or the paper's worked example) within a stated tolerance; Rust's §2 metrics and the Python worker's agree on the same series.
- **Look-ahead:** a regime label, a tercile or a forecast for day *d* is unchanged when every day after *d* is deleted.
- **Determinism:** the same inputs and seeds give the same report, byte for byte.
- **The trial count:** a sweep of k trials, m manual runs and j adjustments applied raise the family's N by k + m + j, and DSR uses it.
- **Adjustments:** a view's metrics equal those of the same filters and percentage worked out by hand on the fixture's trades; applying identical settings twice adds no trial.
- **Purging:** a trade crossing a walk-forward boundary is purged, and the embargo holds.
- **The hold-out:** nothing reads a locked hold-out; spending it twice is refused.

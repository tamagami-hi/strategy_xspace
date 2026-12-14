# Strategy space: the second analytics review

The operator's copy of the second review another session wrote in his Google Drive, as a new section of "Strategy space: analytics and CI review" (the first is [analytics-and-ci-review.md](../2026-12-11/analytics-and-ci-review.md)), committed as he asked on 2026-12-14 so that the plans and tally can cite it. The text is the review's own, unchanged, under its own heading; what was built from it is R7-R1 to R7-A6, and the questions it raised are [round-7-questions.md](round-7-questions.md).

## Second review, December 14 2026 (main at ddd08a3, after rounds 5 and 6)

## Verdict

Rounds 5 and 6 did most of what the first review asked. Every misleading test and every item marked drop is gone, six of the seven fixes are in, and ten of the eleven missing analytics now exist as a decisions group (entry, filters, events, exits, triggers, cost sensitivity, tail) plus the walk-forward plateau map. What is left is smaller but matters for decisions: the variance premium still has a clock problem for positions that do not run to expiry, the IV percentile filter mixes expiry days, and the new stop and target sweep is in-sample and fills at the exact level.

Paths below are under python/ssp_worker/ unless stated.

### First-review findings: status

### Fixed

- MAE and MFE: charts now read positions and add a credit-scaled view (analyses/charts.py); exits adds MAE and MFE as a share of credit.
- Cost waterfall: the measured spread slippage is now its own step (analyses/charts.py:130-152).
- Time-of-day and leg breakdowns: mean per position with a 95% interval clustered by day (analyses/charts_breakdowns.py).
- Regime tables: mean daily P&L with a Student-t interval (analyses/conditional.py).
- Monte Carlo: now a stationary block bootstrap of days (analyses/montecarlo.py:71-90), so loss clustering is kept.
- Greek attribution: queued for every run on quotes and shown on the Performance tab.
- IV and VIX rank: P&L by IV percentile now lives in filters; the rank items stay only as context.
- Variance premium on the 365-day against sessions mismatch: now computed per position over its own hold on one basis (hold_variance.py). See the new finding below for what is still off.

### Dropped as advised

- Wilcoxon and win-rate binomial, sign-flip permutation, the Sharpe difference of the best two trials (a test guards against their return).
- Shapiro-Wilk and Anderson-Darling (histogram only now), ADF and KPSS (CUSUM and rolling kept), Ljung-Box, ACF and PACF (replaced by loss after loss, analyses/dependence.py).
- ARCH-LM, McLeod-Li, GARCH persistence and HAR; Markov and HMM regimes; PELT and Binseg (BOCPD kept).
- Every sizing figure: Kelly variants, optimal f and the iid ruin curve.
- White's Reality Check and StepM; snooping keeps SPA and the model confidence set.

### Still open

- Walk-forward efficiency ratio: still a headline item (analyses/walk_forward.py:113). It now warns on short windows, but it is still the ratio of two noisy means.
- Last-day IV rank and VIX rank items (analyses/options.py:143-168): harmless now, but they say nothing a decision uses.
- Return on margin: margin is still an opt-in analysis, so most runs show no return on SPAN margin.

### Missing analytics from the first review: status

- Done: P&L by entry time, DTE 0 against DTE 1 per underlying, P&L by IV percentile and by IV less realised, gap size, day shape and event days, MAE and MFE as a share of credit with stop and target sweeps, premium captured and the minute MTM path, re-entry triggers, cost sensitivity at 0, 0.5, 1 and 2%, the worst-days tail table, the walk-forward parameter plateau map.
- Partly done: adjustment triggers. The fills name re-entries but not adjustments, so an adjustment shows only under its exit reason.
- Not done: return on SPAN margin in every run (above).

### New findings

- Variance premium for positions that do not run to expiry (hold_variance.py:136). The implied variance over a hold is IV squared times calendar hours over 365 days. That is right for a DTE 0 position held to the 15:30 expiry, but a DTE 1 position held from 09:20 to 15:15 gets only about 20% of the IV's variance (6 of about 30 calendar hours), while that session carries closer to 45% of the variance to expiry. The premium on such holds reads roughly half too low, so DTE 1 looks worse than DTE 0 when both are fairly priced. It feeds options.variance_premium_hold, options.iv_minus_realised_hold and the IV less realised quarters in filters.
- IV percentile filter (analyses/decisions/filters.py, iv_label). It ranks the day's opening nearest-expiry ATM IV against the closing IVs of up to 120 earlier sessions of every DTE. Nearest-expiry ATM IV carries a DTE pattern (options.py says so itself), and the open usually differs from the close, so the quarter a day lands in mostly reflects its DTE and the time of day, not the volatility regime.
- Stop and target sweep (analyses/decisions/exits.py, swept). A stop is taken to fill exactly at its level with the position's original costs, while a short straddle's stop usually fires in a fast move and fills worse. The 22 stop levels and 10 target levels are scored on the same positions that choose them, with no out-of-sample check, so the best level will look better than it will trade. Stops and targets are swept alone, never together.
- Two labels known only after the fact sit in filters: the day's shape (known at the close) and IV less realised (known at the exit). Both carry a warning, but sitting beside real entry filters invites building a filter on them.
- Volatility-targeted sizing in conditioning (analyses/conditioning.py, scaled_sizes) has no cap and no rounding to lots, so on a calm day it can imply several times the run's size and a P&L no account could have made.
- Sharpe and Calmar already exist: Rust's metrics.json carries sharpe, sharpe_lo, sortino, calmar, psr_0 and min_trl, and the compare page shows them. Python recomputes them only per regime and in the bootstrap (sharpe there, no calmar). What is missing is their uncertainty: Calmar annualised from about 70 sessions swings a lot, and no figure shows it with an interval or on margin.

### Round 7 task list

### Step 1: remove what isn't useful

- Take the last-day IV rank and VIX rank items out of the options items; keep the rank chart (small).
- Move the walk-forward efficiency ratio from the headline items into the window table, with its warning (small).
- Move day shape and IV less realised out of filters into a describe-the-day group, so filters holds only what is known at entry (small).

### Step 2: fix what's wrong

- Put implied variance on a trading-time clock: split the IV's variance between sessions and nights by weights measured from the realised data (or by a fixed session share), and test that a fairly priced DTE 1 intraday hold reads near zero premium (medium).
- Base the IV percentile filter on India VIX at entry (vix_entry is already in trades.parquet) or on history of the same DTE, and test that a DTE pattern alone does not move a day's quarter (small to medium).
- Stop and target sweep: fill the stop at the next second's price or add the view's slippage at the touch, mark the best level as in-sample, and add a split-half check that picks the level on the first half and scores it on the second (medium).
- Cap the volatility-targeted size (for example at twice the run's size) and round it to whole lots (small).

### Step 3: add analytics for any strategy

- Strategy scorecard: one table with net P&L, Sharpe with its interval, Calmar with a bootstrap interval and the session count, max drawdown, PSR, min TRL against the days run, return on margin, and a plain enough-data flag. Read Rust's metrics instead of recomputing (medium).
- Return on SPAN margin in every full run when the margin data exists: promote margin from opt-in, and add Sharpe and Calmar on margin (small to medium).
- Edge stability over time: rolling and expanding mean P&L per position with its interval, and rolling 20 and 60-session Sharpe and Calmar, so a fading edge shows early (small).
- Breakdowns that any strategy needs: per book or side, by holding time and by weekday, per position with clustered intervals (small).
- Split-half stability for every breakdown: for each bucket, does the sign of the mean hold in the first and second half of the run? This guards every best-bucket reading against chance (medium).
- Name adjustments in the fills so the triggers analysis can score each adjustment against holding on (needs a Rust change; medium).

# Returns, risk, volatility and regimes: a reference

**Status: reference, researched 2026-10-29 by a research agent for the planning of the engine's analytics. Facts from outside; the decisions that use them are in [decisions.md](../decisions.md).**

## How to use this

- Each section gives, per metric: the definition in plain-text maths, the backtest inputs, how to read it, the pitfalls, the implementation (a maintained Python function verified against its source or docs on 2026-10-29, or "implement directly") and where it runs.
- Hypothesis tests on the strategy's edge, multiple testing, PSR/DSR, PBO, walk-forward and bootstrap are in [validation-and-overfitting.md](validation-and-overfitting.md) and are not repeated here.
- **Inputs.** **D** is the daily net P&L series in rupees with its capital base and each day's context (date, weekday, DTE, expiry flag, India VIX, gap, event tags, regime labels). **T** is the trade ledger: entry and exit time, legs, fills, mid at decision, quantity and charges. **P** is the mark-to-market path inside each trade, at 1 s or 1 min. **M** is market data from the archive: spot, futures, India VIX, the option chain (bid, ask, LTP) and the header's risk-free rate. **B** is the benchmark (NIFTY 50 spot).
- **Where it runs.** **E** means the engine (Rust) during the replay, because only the replay sees the 1 s path. **R** means Rust at the end of every run: O(N) in days or trades, deterministic and cheap. **W** means the on-demand Python analytics worker: model fitting, iterative estimation and plots. **S** means computed once per underlying-day as shared market context, not per run. **G**, added with the build, means Rust in a `market_read` job, only when a user asks ([analytics-plan](../next/analytics-plan.md) §7).
- **Versions checked:** statsmodels 0.15.0, arch 8.0.0, hmmlearn 0.3.3 (README: "under limited-maintenance mode"), ruptures 1.1.10, vollib 1.0.11 / py_vollib 1.0.12 (2026-06-01; `vollib` is now the canonical name and `py_vollib.*` a deprecated alias), quantstats 0.0.86, empyrical-reloaded 0.7.1, pyfolio-reloaded 0.10.1, riskfolio-lib 7.4.0, scipy 1.18.1, numpy 2.5.4, pandas 3.1.0 (PyPI). In the text, `qs` means `quantstats.stats` and `ep` means `empyrical`.
- **Project rules that bind every item:** rule 5 (an unknown price stays unknown: no forward fill into MTM, IV or realised volatility), rule 6 (no look-ahead: § 11 lists the traps) and rule 7 (no invented defaults: every threshold below is illustrative, and a real one is a decision).

## Summary

| Metric / analysis | Question it answers | Inputs | Runs | Library | Chart |
| --- | --- | --- | --- | --- | --- |
| Capital base and return series | what a "return" is here | D + sizing rule | R | implement directly | equity in ₹ and % |
| Annualisation, Lo correction | does √A overstate the ratio | D | R | implement (ACF) | — |
| Total P&L, annualised P&L, CAGR | how much | D | R | `qs.cagr` or implement | equity curve |
| Sharpe | return per unit of total risk | D | R | `ep.sharpe_ratio`, `qs.sharpe` | rolling Sharpe |
| Sortino | return per unit of downside | D | R | `ep.sortino_ratio`, `qs.sortino` | rolling Sortino |
| Adjusted Sharpe (Pezier–White) | Sharpe penalised for skew and kurtosis | D | R | implement | — |
| Omega | probability-weighted gains vs losses at threshold L | D | R | `ep.omega_ratio`, `qs.omega` | Omega curve |
| Gain-to-Pain | monthly gains per unit of pain | D, monthly | R | `qs.gain_to_pain_ratio` | monthly heatmap |
| Win rate, payoff, profit factor, expectancy | the per-trade edge | T | R | implement on T (`qs` works on series only) | trade P&L histogram |
| SQN | consistency of R-multiples | T | R | implement | R-multiple histogram |
| Tail ratio, common-sense ratio | right tail vs left tail | D | R | `qs.tail_ratio`, `qs.common_sense_ratio` | histogram |
| Drawdown episodes | how deep, how long, recovered or not | D, P | R (intraday: E) | `qs.drawdown_details` or implement | underwater curve, top-5 table |
| Calmar, MAR, Sterling, Burke, recovery factor | return per unit of drawdown | D | R | `ep.calmar_ratio`, `qs.recovery_factor`; Sterling and Burke implement | — |
| Ulcer Index, UPI | depth × duration of pain | D | R | `qs.ulcer_index`, `qs.ulcer_performance_index`, riskfolio `UCI_Abs` | underwater curve |
| DaR, CDaR | the tail of the drawdown distribution | D | R | `riskfolio.RiskFunctions.DaR_Abs`, `CDaR_Abs` | drawdown histogram |
| VaR, ES (historical, normal, Cornish–Fisher) | a bad day's loss | D | R | `qs.value_at_risk` (normal), `qs.conditional_value_at_risk(method="historical")`; CF implement | histogram with VaR/ES lines |
| Filtered historical simulation VaR | a bad day's loss given today's vol | D, GARCH σ | W | arch + implement | VaR exceptions chart |
| Streaks, runs test, P(k losses in a row) | do losses cluster | T, D | R | `statsmodels.sandbox.stats.runs.runstest_1samp`; recursion implement | streak histogram |
| MAE, MFE, edge ratio | stop and target placement, entry quality | P | E | implement | MAE/MFE scatter |
| Holding time, time of day, weekday, DTE | where the edge lives | T, D | R | implement | bars, DTE × weekday heatmap |
| Per-leg P&L | which leg earns, which leg hedges | T | E→R | implement | stacked bars |
| Spread, slippage, charges (implementation shortfall) | how much friction | T, M | E | implement | cost waterfall |
| Kelly, fractional Kelly, optimal f, risk of ruin | how big to trade | T, D | R (Monte Carlo: W) | `qs.kelly_criterion` (discrete only); implement | growth vs fraction curve |
| Skew, excess kurtosis, Jarque–Bera | is the distribution normal | D | R | `scipy.stats.skew`, `kurtosis`, `jarque_bera` | histogram with normal overlay |
| Shapiro–Wilk, Anderson–Darling, QQ | how fat the tails are | D | W | `scipy.stats.shapiro`, `anderson(..., method=)`, `probplot`; `statsmodels.graphics.gofplots.qqplot` | QQ plot |
| ACF, PACF, Ljung–Box | serial dependence | D | R (plots: W) | `statsmodels.tsa.stattools.acf`, `pacf`; `statsmodels.stats.diagnostic.acorr_ljungbox` | ACF/PACF bars |
| ADF, KPSS, CUSUM | is the edge stable | D | W | `statsmodels.tsa.stattools.adfuller`, `kpss`; `statsmodels.stats.diagnostic.breaks_cusumolsresid` | rolling mean, CUSUM |
| ARCH-LM, McLeod–Li | does volatility cluster | D, M | W | `statsmodels.stats.diagnostic.het_arch`; `acorr_ljungbox` on squares | ACF of squared returns |
| GARCH(1,1), GJR, EGARCH | conditional volatility | M daily, D | W | `arch.arch_model` | conditional σ overlay |
| Realised vol (5 min, subsampled, kernel, bipower) | how volatile the session was | M at 1 s | S | implement | signature plot, RV series |
| HAR-RV | tomorrow's realised vol | RV | S/W | `arch_model(mean="HAR")` or statsmodels OLS | forecast vs realised |
| Vol-targeting and vol filters | does conditioning on vol help | D, σ forecast | W | implement | P&L by forecast-vol tercile |
| Markov switching (Hamilton) | latent market regimes | M | W | `statsmodels.tsa.regime_switching.markov_regression.MarkovRegression` | regime-shaded equity |
| Gaussian HMM | multivariate regimes | M | W | `hmmlearn.hmm.GaussianHMM` + own forward filter | regime-shaded equity |
| PELT, binary segmentation | structural breaks, in hindsight | D, M | W | `ruptures.Pelt`, `ruptures.Binseg` | breaks on the equity curve |
| BOCPD (Adams–MacKay) | causal breaks | D, M | W (or R) | implement | run-length posterior heatmap |
| Rule regimes (VIX, trend, RV tercile, gap, expiry, events) | when does it work | D | R | implement | conditional performance bars |
| IV, Greeks per position | current exposure | M, positions | E | vollib (W reference); implement in Rust | Greeks time series |
| Greeks P&L attribution | why it made or lost money | M, positions | G, when asked (ANA-12) | implement | stacked attribution bars |
| IV vs RV, variance risk premium | is vol rich | M, RV | S/W | implement | IV − RV spread |
| IV rank, IV percentile | is vol cheap or dear | India VIX, ATM IV | S | implement | IVR line |
| Smile within one expiry (RR, BF, slope, SVI) | smile shape | M chain | G and W, when asked; no SVI or snapshot in the build ([analytics-plan](../next/analytics-plan.md) §7) | implement; SVI via `scipy.optimize` | smile snapshot |
| Alpha, beta, Treynor–Mazuy, capture | market exposure | D, B | R (HAC: W) | `ep.alpha_beta`, `ep.up_capture`, `ep.down_capture`; statsmodels OLS | scatter vs NIFTY |
| Information ratio | active return per active risk | D, B | R | `qs.information_ratio` | rolling IR |
| Correlation with NIFTY, \|NIFTY\|, ΔVIX | what drives P&L | D, B, M | R | `numpy.corrcoef` | rolling correlation |
| Monte Carlo fan | the range of outcomes | D | W | see validation-and-overfitting.md | fan chart |

## 1. Return construction (decide this before any ratio)

**The base series.** Daily net P&L in rupees: `P_t = realised P&L of trades closed on t + ΔMTM of positions open across t − charges on t`. Prices are integer paise, so summing in paise and converting once avoids rounding drift. Every ₹ metric (P&L, drawdown in ₹, VaR in ₹, profit factor, expectancy) needs no capital base. Every % metric does.

**Capital bases** (the choice is a decision, and rule 7 forbids a default capital):

- *Fixed declared capital K*: `r_t = P_t / K`, `E_t = K + Σ_{s≤t} P_s`. The curve is additive and does not compound. It matches fixed-lot sizing.
- *Margin used that day*: `r_t = P_t / M_t`, where `M_t` is the peak margin blocked during day t. An intraday strategy must fund the peak, not the average. Denominators vary, so the r_t cannot be compounded into a tradable equity curve, and a day with little margin and a small P&L posts a large "return". Margin is SPAN plus exposure margin (ELM), and the net premium payable (ANA-17), and is not in the archive. The exchange's own daily SPAN and ELM files give it, so `M_t` is the clearing corporation's minimum on its published parameters, not a broker's (the SPAN margin plan §1, §3). SEBI's 2024 measures (circular 2024/132 §5.6) add 2% of ELM to a short option on the day it expires, for index options by NCL's FAQ; NSE's contract ELM file already holds it (4% and 5% where the day before reads 2% and 3%, on all 25 stored days of the 55 read with an index option expiring, 2026-09-01 to 2026-11-23, [c2-span-files](../reports/2026-11-24/c2-span-files.md) §5), so nothing is added to the file's rate. §5.2 of the same circular takes the calendar spread's benefit away on that day, and the SPAN file says so itself.
- *Peak margin over the run*: `K = max_t M_t`. One constant base, comparable across strategies, and conservative.
- *Compounding* (lots scale with equity): `r_t = P_t / E_{t−1}`, `E_t = E_{t−1}(1 + r_t)`. Use only when the sizing rule scales lots; lot discreteness then matters.
- **Pitfall.** quantstats and empyrical build drawdowns and CAGR from `cumprod(1 + r)`, which is compounding. Fed fixed-lot returns, they report a drawdown % and CAGR the strategy never had. For fixed-lot runs, compute drawdown on `E_t` in ₹ and as `DD_t / K` (§ 2.3). `qs.calmar` has `compounded=False` for this.

**Flat days.** Suppose a strategy trades on a fraction π of days, with per-active-day mean m and standard deviation s, and m ≪ s. Over all days, `mean = πm` and `sd ≈ √π·s`, so `SR_all ≈ √π·m/s` and `SR_all·√A = √(πA)·m/s`. Computing SR on active days only and multiplying by √A overstates it by `1/√π`. An expiry-day-only NIFTY strategy (π ≈ 50/248) is overstated about 2.2×.

- Either include flat days as zeros when the capital is committed and annualise by A, or use active days only and annualise by the active-day count per year `πA`. The error is mixing the two.
- Zeros also distort other metrics. A point mass at 0 invalidates normality tests and ACF readings. Quantile metrics collapse: historical VaR(5%) is 0 when more than 95% of days are flat. Zeros shrink the Sortino denominator (§ 2.1).
- Report the activity rate π beside every ratio, and run the tail and distribution diagnostics on active days.

**Annualisation.**

- A is the number of sessions per year, taken from the archive's own calendar. NSE has had roughly 245–250 sessions a year recently (unverified); 252 is a convention.
- Mean scales by A, sd by √A, SR by √A, but SR by √A only for serially uncorrelated returns. In general (Lo 2002, eq. 20): `SR(q) = η(q)·SR`, with `η(q) = q / √(q + 2·Σ_{k=1}^{q−1} (q−k)·ρ_k)` and ρ_k the k-th autocorrelation. Positive ρ means √q overstates. `qs.smart_sharpe` applies an AR(1)-style penalty `√(1 + 2Σ((n−k)/n)·ρ₁^k)` instead.
- `CAGR = (E_N/E_0)^(A/N) − 1` for compounding curves. For additive curves report annualised P&L `= A·mean(P_t)` and annualised P&L / K.
- Below a minimum length (a decision), print the raw period figures. Annualising a 3-month test extrapolates.

**Risk-free rate.**

- **Corrected 2026-10-29 by the operator's ENG-8:** the rate this platform uses is the **RBI repo rate the admin enters**, date-effective, in the table `risk_free_rates`; nothing fetches it.
- The header's `risk_free_rate`, as found: a decimal (tickvault converts its broker's percent, e.g. 5.3324 → 0.053324, and validates it to [0, 1]), fetched once a day with an environment-variable fallback, and not recording which instrument it is or whether a day used the fallback. That is why it is kept only for comparison (`tickvault_rate`) and never used.
- The daily excess return is `r_t − rf/A` (simple) or `r_t − ((1+rf)^(1/A) − 1)`. The analytics plan §1 fixes the simple form, deducted on the run's entered capital (ANA-7).

**Aggregation levels.**

- *Per trade*: win rate, payoff, expectancy, SQN, MAE/MFE.
- *Per day*: Sharpe, Sortino, drawdown, VaR/ES, regime and DTE tables.
- *Per expiry cycle or week*: the natural unit for weekly-expiry strategies. It removes intra-cycle dependence (a position held Wednesday to Tuesday produces correlated daily marks); annualise by √52 or by cycles per year.
- *Per month*: the heatmap and Gain-to-Pain.
- Report the unit with every ratio. The same strategy's daily and per-trade Sharpe differ by design.

**Intraday granularity and the price basis.**

- Drawdown on daily closes understates risk for short-gamma intraday strategies. The intraday equity (1 s, or 1 min minima and maxima) gives the intraday max drawdown and the max intraday loss and profit per day, which can be far from the close-to-close figures.
- The MTM price basis must be stated:
  - *mid* `(bid+ask)/2`, the fair value;
  - *exit side*: bid for longs, ask for shorts, the liquidation value and the conservative choice;
  - *LTP*: stale for illiquid strikes.
- A second without a valid quote for a held leg leaves the MTM unknown (rule 5). Path metrics are computed over known seconds and report their coverage.

## 2. Performance and risk metrics

### 2.1 Return per unit of risk

- **Sharpe** (Sharpe 1966, 1994).
  - Definition: `x_t = r_t − rf_t`, `SR = mean(x)/sd(x)` with sd at ddof = 1, annualised `SR·√A` (see § 1).
  - Reads as excess return per unit of total volatility.
  - Pitfalls: it penalises upside volatility, and it is blind to skew. A short-option book shows a high Sharpe until the tail day, so pair it with Sortino, CVaR and drawdown.
  - Library: `ep.sharpe_ratio(returns, risk_free=0, period='daily')`, `qs.sharpe(returns, rf, periods=252, smart=False)`. Runs R.
- **Adjusted Sharpe** (Pezier & White 2008).
  - Definition: `ASR = SR·[1 + (S/6)·SR − ((K−3)/24)·SR²]`, with S the skewness and K the (non-excess) kurtosis, all at one frequency. It is not invariant to that choice.
  - Penalises negative skew and fat tails. Implement directly; runs R.
- **Sortino** (Sortino & van der Meer 1991; Sortino & Price 1994).
  - Definition: `SoR = (mean(r) − T) / DD_T`, with `DD_T = √( (1/N)·Σ_{t=1..N} min(r_t − T, 0)² )`. N counts all observations, not only the losing ones; T is the target (0 or rf). Annualise by √A.
  - Pitfalls: implementations that divide by the count of negative days, or take the sd of negative returns, give very different numbers. `qs.sortino` and `ep.sortino_ratio` both use all N (verified in source), with T = 0 after subtracting rf (qs) or `required_return` (ep).
  - With many flat days, the zeros enter N and shrink DD_T: state π.
- **Omega** (Keating & Shadwick 2002).
  - Definition: `Ω(L) = Σ max(r_t − L, 0) / Σ max(L − r_t, 0)`, equivalently `∫_L^∞ (1−F) / ∫_{−∞}^L F`. Then `Ω(L) = 1 + (mean − L)/E[(L − r)+]`.
  - It uses every moment. Report it as a curve over L, not one number.
  - Library: `ep.omega_ratio(returns, risk_free=0.0, required_return=0.0, annualization=252)`, `qs.omega`. Runs R.
- **Gain-to-Pain** (Schwager 2012).
  - Definition: `GPR = Σ r_m / |Σ_{r_m<0} r_m|` over monthly returns. Above 1 is good, above 2 rare.
  - Pitfall: the daily variant (`qs.gain_to_pain_ratio(returns, rf=0, resolution="D")`, which defaults to daily) differs from Schwager's monthly one; pass `resolution="M"`. Runs R.
- **Tail ratio.** `|Q_0.95(r)| / |Q_0.05(r)|`. Below 1 means the left tail dominates. Library: `ep.tail_ratio`, `qs.tail_ratio(returns, cutoff=0.95)`. Collapses with many flat days.
- **Common-sense ratio.** `profit factor × tail ratio` (`qs.common_sense_ratio`; origin unverified).
- **CPC index.** `PF × win rate × payoff` (`qs.cpc_index`).
- **Stability.** R² of a linear fit of cumulative (log) equity on time (`ep.stability_of_timeseries`). Cheap, R.

### 2.2 Trade-level edge (on T, per trade; quantstats computes these on a return series, which is not per trade)

- **Win rate** `p = n_win/n`. **Payoff ratio** `W̄/|L̄|`. **Profit factor** `PF = Σ wins / |Σ losses| = p·W̄ / ((1−p)·|L̄|)`.
- **Expectancy** `E = p·W̄ − (1−p)·|L̄|`, which equals the mean trade P&L. In R-multiples, `R_j = P&L_j / initial risk_j`.
  - Initial risk is defined for spreads (max loss) and for stop-based exits. For naked short options it is undefined, so the unit (premium, margin or stop distance) is a decision.
- **SQN** (Tharp 2008): `SQN = √N·mean(R)/sd(R)`. Tharp caps N at 100 in later editions (unverified). It is a t-statistic in disguise: see validation-and-overfitting.md for its inference.
- **Pitfalls.**
  - A high win rate with a low payoff is the short-premium signature; PF and expectancy carry the truth.
  - Win/loss classification should be on net-of-charges P&L, with a zero-P&L rule stated (`qs` counts 0 as a win in `profit_factor`).
- Cheap: R.

### 2.3 Drawdowns

- **Definitions.**
  - `E_t` is equity, `H_t = max_{s≤t} E_s` the running peak, `DD_t = E_t − H_t ≤ 0` in ₹.
  - Relative drawdown is `DD_t/H_t` (compounding) or `DD_t/K` (fixed capital).
  - `MDD = min_t DD_t`.
- **One episode.**
  - *start* `t_p` is the last date with `E = H` before the trough;
  - *trough* `t_v = argmin DD`;
  - *recovery* `t_r = min{t > t_v : E_t ≥ H_{t_v}}`;
  - *depth* is `DD_{t_v}`;
  - *duration* is `t_r − t_p` in calendar days and in trading days (both, since weekends and holidays inflate calendar days);
  - *decline* is `t_v − t_p`, *recovery time* `t_r − t_v`.
  - An episode with no `t_r` is censored: report "≥ n days, not recovered", never a finite duration.
- **Summary figures.**
  - *Longest drawdown* is the maximum duration over episodes, which is often not the deepest episode.
  - *Time under water* `TUW = #{t : DD_t < 0}/N`; also the total days in drawdown and the number of episodes.
  - *Average drawdown* is `mean(DD_t)` or the mean of episode depths: state which.
  - Report the top-5 episodes as a table: `qs.drawdown_details(drawdown)` or `pyfolio.timeseries.gen_drawdown_table` (pyfolio-reloaded).
- **Pitfalls.**
  - MDD grows with the test length (for zero drift the expected MDD scales with √T; Magdon-Ismail et al. 2004), so compare equal-length windows.
  - The intraday MDD from the 1 s path (E) must be reported beside the daily-close MDD (R).
- **Return per unit of drawdown.**
  - **Recovery factor:** `net P&L / |MDD|` (`qs.recovery_factor`).
  - **Calmar** (Young 1991): `CAGR over 36 months / |MDD over the same 36 months|`.
  - **MAR:** `CAGR since inception / |MDD since inception|`. Software often calls the MAR "Calmar" (`ep.calmar_ratio`, `qs.calmar`); state the window. For additive curves use annualised P&L / |MDD ₹|.
  - **Sterling:** Bacon's form is `(R_a − rf) / mean(|D_j|)` over the n largest drawdowns. The often-quoted original is `CAGR_3y / (|mean of the three annual MDDs| + 10%)` (origin, Deane Sterling Jones, unverified). Implement directly.
  - **Burke** (Burke 1994, unverified issue): `(R_a − rf) / √(Σ_j D_j²)` over episode depths D_j. Implement directly.
- **Ulcer Index** (Martin & McCann 1989): `UI = √( (1/N)·Σ_t (100·DD_t/H_t)² )`, which counts both depth and duration. The **Ulcer Performance Index** (Martin ratio) is `UPI = (R_a − rf)/UI`.
  - Library: `qs.ulcer_index` (fractional drawdown, divides by N−1), `qs.ulcer_performance_index`, `riskfolio.RiskFunctions.UCI_Abs` (on uncompounded cumulative returns) and `UCI_Rel`.
- **DaR and CDaR** (Chekhlov, Uryasev & Zabarankin 2005).
  - `DaR_α` is the (1−α)-quantile of the drawdown magnitudes `|DD_t|` over time.
  - `CDaR_α` is the mean of the worst α-fraction of `|DD_t|`. α → 0 gives MDD; α = 1 gives the average drawdown. It is coherent and optimisable, and less hostage to one episode than MDD.
  - Library: `riskfolio.RiskFunctions.DaR_Abs(X, alpha=0.05)` and `CDaR_Abs(X, alpha=0.05)` (uncompounded), plus the `_Rel` variants.
- All of 2.3 is O(N): R, except the intraday path (E).

### 2.4 Tail risk on a day

- **Historical:** `VaR_α = −Q_α(P)`, `ES_α = −mean(P_t | P_t ≤ Q_α(P))`, with α = 0.05 or 0.01, in ₹ on P_t (no base needed). ES is coherent and VaR is not sub-additive (Artzner et al. 1999; Acerbi & Tasche 2002; Rockafellar & Uryasev 2000). Basel's FRTB moved market-risk capital to ES at 97.5%.
- **Normal (parametric):** `VaR = −(μ + σ·z_α)` with `z_α = Φ⁻¹(α)`; `ES = −(μ − σ·φ(z_α)/α)`.
- **Cornish–Fisher, or modified VaR** (Cornish & Fisher 1938; Zangari 1996; Favre & Galeano 2002):
  - `z_cf = z + (z²−1)·S/6 + (z³−3z)·K_e/24 − (2z³−5z)·S²/36`, `VaR = −(μ + σ·z_cf)`, with K_e the excess kurtosis.
  - Pitfall: the expansion is a valid, monotone quantile only inside a domain of (S, K_e) (Maillard 2012). Short-option P&L with large negative S and K_e often lies outside it, where CF can understate.
- **Filtered historical simulation** (Barone-Adesi, Giannopoulos & Vosper 1999):
  - Standardise `z_t = P_t/σ̂_t` with a GARCH σ̂, take the empirical quantile of z, and rescale by tomorrow's σ̂.
  - Gives a conditional VaR that reacts to clustering; runs W.
- **Pitfalls and libraries.**
  - `qs.value_at_risk` is normal-parametric only (`norm.ppf(1−confidence, μ, σ)`).
  - `qs.conditional_value_at_risk` defaults to `method="parametric"`; pass `"historical"`.
  - `ep.value_at_risk` and `ep.conditional_value_at_risk` are historical.
  - With N days, the 1% quantile rests on N/100 points: show the count.
- Cheap: R (FHS: W).

### 2.5 Streaks and serial dependence of outcomes

- **Streaks.** Longest win and loss streaks, in trades and in days; `qs.consecutive_wins` and `qs.consecutive_losses` on series.
- **Wald–Wolfowitz runs test** (1940).
  - With n₁ wins, n₂ losses and R runs: `E[R] = 2n₁n₂/n + 1`, `Var[R] = 2n₁n₂(2n₁n₂ − n)/(n²(n−1))`, `Z = (R − E[R])/√Var[R]`.
  - Fewer runs than expected means outcomes cluster. Library: `statsmodels.sandbox.stats.runs.runstest_1samp(x, cutoff="mean", correction=True)`; use cutoff 0 on P&L.
- **P(at least k losses in a row in n trades)**, for i.i.d. trades with loss probability q = 1 − p.
  - With `a_m = 1` for m < k, `a_n = Σ_{j=0}^{k−1} q^j·p·a_{n−j−1}` for n ≥ k; then `P = 1 − a_n` (check: `a_k = 1 − q^k`).
  - The expected longest losing run is `≈ log_{1/q}(n·p)` (Schilling 1990).
  - O(n·k), R.
- **Pitfall.** The formulas assume independence. If the runs test or the ARCH-LM test on P&L (§ 6) rejects it, losing streaks are longer than the formula says.

## 3. Trade analytics

- **MAE / MFE** (Sweeney 1996).
  - For trade j with MTM path π_j(t), t ∈ [entry, exit], on the same price basis as P&L: `MAE_j = min_t π_j(t)` (≤ 0) and `MFE_j = max_t π_j(t)` (≥ 0).
  - Read the *final P&L vs MAE* scatter: if winners rarely went below −X, a stop near X cuts losers and spares winners.
  - Read the *MFE vs final* scatter: exit efficiency `final/MFE` shows the profit given back.
  - Normalise by premium received, by margin or by the underlying's σ̂ so trades are comparable.
  - Runs E: a running min/max per open trade over known seconds, recording the time of each extreme and the coverage.
- **Edge ratio, or e-ratio** (Faith 2007).
  - `e(n) = mean_j(MFE_j(n)/v_j) / mean_j(|MAE_j(n)|/v_j)` over a fixed horizon of n bars after entry, independent of the exit rule. Faith uses `v_j = ATR` at entry; for options use σ̂ or premium.
  - Above 1 means entries have an edge. Computed for several n; E/R.
- **Holding time.** Distribution, and P&L vs holding time. Intraday exits at a fixed clock time make it degenerate: say so.
- **Time of day.** P&L by entry bucket (e.g. 15 min), plus the *average intraday P&L curve*: mean cumulative P&L by minute of the session (09:15–15:30 IST), which shows when theta and gamma pay. R.
- **Day of week.**
  - Confounded with DTE for weekly expiries. NIFTY weekly expiry moved from Thursday to Tuesday in September 2025 (exact first date unverified), SENSEX moved to Thursday, and since 20 November 2024 BANKNIFTY, FINNIFTY, MIDCPNIFTY and BANKEX have monthly contracts only.
  - So weekday effects are not comparable across those dates. Show the DTE × weekday cross-table; DTE is the structural variable.
- **DTE buckets.**
  - Take DTE from the file's `expiry_date` and the archive's session calendar, never from weekday arithmetic: holidays move expiry to the previous session.
  - The literature reports both *trading-day DTE* (0 is expiry day; 0–4 for a weekly) and *calendar-day DTE* (0–6 for a weekly). **This project counts calendar days only** (the operator's ENG-9, 2026-10-29).
  - Monthly-only indices reach about 30 or more calendar days, so DTE 0–6 exists only in the last week of their month. Buckets: 0, 1, 2, 3, 4, 5, 6, 7–10, 11–15, 16+ (illustrative).
  - Per bucket: days, trades, total and mean P&L, win rate, PF, worst day, and share of total P&L. R.
- **Per leg.** P&L, MAE and charges per leg role (short CE, short PE, wings, futures hedge) and each leg's contribution. Show what the hedge costs and when it paid. E (tagging) → R.
- **Implementation shortfall** (Perold 1988).
  - `IS = paper P&L at decision prices − realised P&L`. Decompose per trade into:
    - *spread cost* `|fill − mid_at_fill|·qty`;
    - *delay or slippage* `(mid_at_fill − mid_at_decision)·side·qty`, where the fill comes from data at or after the decision (rule 6);
    - *opportunity cost* for unfilled orders;
    - *charges*.
  - Report the waterfall *gross at mid → after spread → after slippage → after charges = net*, and `charges / gross P&L` and `costs / gross P&L` per trade, per lot and in total.
  - Add the *break-even cost multiple*: by what factor costs could rise before net P&L reaches 0.
  - The charge schedule changes by date. STT on option sales was 0.0625% of premium, rose to 0.1% on 1 October 2024 and to 0.15% on 1 April 2026; futures STT went from 0.02% to 0.05% on 1 April 2026 (Finance Bill 2026, via secondary sources). So charges are computed from the schedule in force on the trade date, and no rate is a default (rule 7). E.

## 4. Position sizing

- **Kelly, discrete** (Kelly 1956).
  - A bet won with probability p at net odds b (payoff ratio): `f* = p − q/b = (bp − q)/b`.
  - It maximises `E[ln(1 + f·X)]`. `qs.kelly_criterion` implements this on a return series.
- **Kelly, continuous** (Thorp 2006; Merton).
  - For log-normal returns with drift μ and variance σ²: `f* = (μ − r)/σ²`.
  - The growth rate is `g(f) = r + f(μ−r) − f²σ²/2`, with maximum `g* = r + SR²/2`.
  - Half-Kelly earns 75% of the excess growth with half the volatility; `f = 2f*` earns zero excess growth.
- **Empirical Kelly.** `f* = argmax_f Σ_j ln(1 + f·x_j)`, with x_j each trade's return on the capital at risk; a 1-D search, R.
- **Fractional Kelly.** `f = c·f*` with c ∈ (0, 1]. It trades growth for lower drawdown (MacLean, Thorp & Ziemba 2011).
- **Optimal f** (Vince 1990, 1992).
  - With W the largest historical loss: `HPR_j(f) = 1 + f·(P_j/|W|)`, `TWR(f) = Π_j HPR_j(f)`, `f_opt = argmax TWR`, `G = TWR^(1/N)`.
  - Trade one unit per `|W|/f_opt` of equity.
- **Risk of ruin.**
  - Gambler's ruin with fixed even-money bets, p > q and C units of capital: `RoR = (q/p)^C` (Feller 1968).
  - In general, use Monte Carlo on resampled trades with an explicit ruin level (e.g. a −50% drawdown; the level is a decision). Resampling method: validation-and-overfitting.md.
  - `qs.risk_of_ruin` returns `((1−w)/(1+w))^N`, which ignores payoff sizes; do not use it as stated.
- **Caveats.**
  - f* is very sensitive to the error in μ, and over-betting costs far more than under-betting.
  - Short-gamma tails missing from the sample inflate f* and f_opt; f_opt hangs on a single worst trade, and a worse one is coming.
  - Non-stationary edges make yesterday's f* wrong. Margin (SPAN) and lot sizes cap and discretise f.
  - Report Kelly as a diagnostic: "the edge supports at most x", alongside the drawdown at ½ and ¼ Kelly from simulation. It is not a sizing default.
- Closed forms: R. Simulations: W.

## 5. Distribution and dependence

- **Moments.**
  - `S = m₃/m₂^{3/2}`, `K_e = m₄/m₂² − 3` (`scipy.stats.skew(x)`, `scipy.stats.kurtosis(x, fisher=True)`; both biased by default, `bias=False` corrects).
  - Short premium shows S ≪ 0 and K_e ≫ 0. R.
- **Jarque–Bera** (Jarque & Bera 1987).
  - `JB = (N/6)·(S² + K_e²/4)`, asymptotically χ²(2).
  - Poor in small samples. Library: `scipy.stats.jarque_bera`, `statsmodels.stats.stattools.jarque_bera` (returns JB, p, S, K). R.
- **Shapiro–Wilk** (1965): `scipy.stats.shapiro(x)`. Its docs warn that for N > 5000 the p-value may be inaccurate.
- **Anderson–Darling** (1954): weights the tails. Use `scipy.stats.anderson(x, dist='norm', method='interpolate')` (corrected 2026-11-04, against SciPy 1.18). Since 1.17, omitting `method` warns, and from 1.19 the result exposes only `statistic` and `pvalue`. The statsmodels alternative is `statsmodels.stats.diagnostic.normal_ad`. W.
- **QQ plot.** Empirical quantiles against normal (or Student-t) quantiles; an S-shape means fat tails, a bent lower arm a heavy left tail.
  - Library: `scipy.stats.probplot`, `statsmodels.graphics.gofplots.qqplot(x, line='45', fit=True)`. W.
- **Pitfalls.** With large N every normality test rejects; with flat days they test the zeros. Read the QQ plot and the tail metrics, and run on active days.
- **ACF / PACF.**
  - `ρ_k = Σ(x_t − x̄)(x_{t−k} − x̄)/Σ(x_t − x̄)²`, with a ±1.96/√N band.
  - Library: `statsmodels.tsa.stattools.acf`, `pacf`; `statsmodels.graphics.tsaplots.plot_acf`, `plot_pacf`.
  - Positive daily ρ₁ inflates √A annualisation (§ 1) and lengthens drawdowns.
- **Ljung–Box** (1978).
  - `Q = N(N+2)·Σ_{k=1}^{h} ρ_k²/(N−k)`, asymptotically χ²(h − model_df).
  - Take h ≈ ln N (Tsay 2010) or 10 for daily data. Library: `statsmodels.stats.diagnostic.acorr_ljungbox(x, lags=h, model_df=0)`. R (O(N·h)).
- **Stationarity.**
  - **ADF** (Dickey & Fuller 1979; Said & Dickey 1984): `Δy_t = α + βt + γy_{t−1} + Σδ_iΔy_{t−i} + ε`, with H₀ γ = 0 (unit root).
  - **KPSS** (Kwiatkowski et al. 1992): H₀ is level or trend stationarity.
  - Use both: ADF rejects and KPSS does not ⇒ stationary.
  - Library: `statsmodels.tsa.stattools.adfuller`, `statsmodels.tsa.stattools.kpss`; also `arch.unitroot.ADF`, `KPSS`, `ZivotAndrews` (unit root with one break).
- **Where these tests matter.** Daily P&L is nearly always "stationary" by ADF, so the useful questions are elsewhere:
  - for signal inputs (IV − RV spread, VIX level, a z-score), mean reversion;
  - for the P&L, a drifting mean (edge decay): KPSS on P&L, the CUSUM of recursive residuals (`statsmodels.stats.diagnostic.breaks_cusumolsresid`, `recursive_olsresiduals`), and change points (§ 7).
  - W.

## 6. Volatility clustering

- **ARCH-LM** (Engle 1982).
  - Regress `ε_t²` on a constant and `ε²_{t−1..t−q}`; `LM = N·R²`, asymptotically χ²(q).
  - Library: `statsmodels.stats.diagnostic.het_arch(resid, nlags=q)`.
- **McLeod–Li** (1983): Ljung–Box on squared demeaned returns, via `acorr_ljungbox(x**2, ...)`.
- **What to test.** Run both on the underlying's returns and on the strategy's daily P&L. Clustered strategy losses mean i.i.d. Monte Carlo understates drawdowns (block resampling is in validation-and-overfitting.md). W (cheap enough for R if needed).
- **GARCH(1,1)** (Bollerslev 1986).
  - `r_t = μ + ε_t`, `ε_t = σ_t·z_t`, `σ_t² = ω + α·ε²_{t−1} + β·σ²_{t−1}`, with ω > 0, α, β ≥ 0, α + β < 1.
  - Long-run variance `ω/(1−α−β)`; shock half-life `ln 0.5 / ln(α+β)`.
  - Library: `arch.arch_model(y, mean="Constant", vol="GARCH", p=1, o=0, q=1, dist="t")`. Hansen & Lunde (2005) found little that beats GARCH(1,1) for exchange rates and only weak gains from leverage models for equities.
- **GJR-GARCH** (Glosten, Jagannathan & Runkle 1993).
  - `σ_t² = ω + (α + γ·1[ε_{t−1}<0])·ε²_{t−1} + β·σ²_{t−1}`; γ > 0 is the leverage effect.
  - Library: `arch_model(y, vol="GARCH", p=1, o=1, q=1)`; arch's `GARCH` class covers ARCH, GARCH, GJR, TARCH (`power=1.0`), AVARCH and AVGARCH.
- **EGARCH** (Nelson 1991).
  - `ln σ_t² = ω + α(|z_{t−1}| − E|z|) + γ·z_{t−1} + β·ln σ²_{t−1}`. No positivity constraints.
  - Library: `arch_model(y, vol="EGARCH", p=1, o=1, q=1)`.
  - `dist` accepts `"normal"`, `"t"`, `"skewt"` and `"ged"`.
- **GARCH pitfalls.**
  - Scale returns to roughly percent units (`rescale=True` or ×100).
  - Persistence α + β ≈ 1 is common.
  - Fit on daily close-to-close data. Intraday GARCH needs the U-shaped intraday seasonality removed first (Andersen & Bollerslev 1997).
  - Without look-ahead: `res = am.fit(last_obs=split)` estimates on data up to `split`, and `res.forecast(horizon=1, start=split)` then filters later data with those fixed parameters. Refit on a schedule over an expanding or rolling window.
  - Fitting once on the full sample and reading in-sample σ̂_t leaks the parameters. W.
- **Realised volatility from 1 s data** (Andersen, Bollerslev, Diebold & Labys 2001, 2003).
  - On a grid Δ, `r_{t,i} = ln S_{t,i} − ln S_{t,i−1}`, `RV_t = Σ_i r²_{t,i}`, annualised vol `√(A·RV_t)`.
  - **Microstructure.** At 1 s, RV is dominated by noise, and the sign of the bias depends on the instrument:
    - traded futures and options suffer bid–ask bounce: negative autocorrelation, so RV is biased up;
    - the computed spot index suffers stale constituent prices (non-synchronous trading, Lo & MacKinlay 1990): positive autocorrelation, so RV is biased down.
  - **Remedies.**
    - Choose Δ from the *volatility signature plot* (mean RV against Δ from 1 s to 30 min; Andersen et al. 2000). Measure it on this archive (rule 19); do not assume it. [The run of 2026-11-05](../../market_data/reports/2026-11-05/signature.md) did: every index's line falls over the first seconds and then rises, and the plot's reading is in [analytics-plan](../next/analytics-plan.md) §6.
    - The default is 5 min, which gives 75 returns per 375-minute session. Liu, Patton & Sheppard (2015, 400+ estimators, 31 assets) found 5-minute RV hard to beat significantly.
    - *Subsampled RV*: average the 5-min RV over every 1 s offset of the grid.
    - *Two-scale RV* (Zhang, Mykland & Aït-Sahalia 2005).
    - *Realised kernels* (Barndorff-Nielsen, Hansen, Lunde & Shephard 2008), consistent under noise.
    - *Bipower variation* `BV = (π/2)·Σ|r_i||r_{i−1}|` with jump part `max(RV − BV, 0)` (Barndorff-Nielsen & Shephard 2004).
  - **Coverage.** RV covers the session only. Close-to-open variance is added separately for whole-day volatility (Hansen & Lunde 2005), or reported apart.
  - **Gaps (rule 5).** A grid point with no frame within a tolerance makes its two adjacent returns unknown, and previous-tick interpolation over the gap is a forward fill. Report RV with its coverage, or scale by `n/n_known` (a decision; scaling assumes the missing intervals are typical).
  - Library: none maintained and verified for realised kernels; implement directly, about a page of numpy. Compute once per underlying-day as shared context (S), never per run.
- **HAR-RV** (Corsi 2009).
  - `RV_{t+1} = β₀ + β_d·RV_t + β_w·RV_t^{(w)} + β_m·RV_t^{(m)} + ε`, with `RV^{(w)} = (1/5)Σ_{i=0}^{4} RV_{t−i}` and `RV^{(m)} = (1/22)Σ_{i=0}^{21} RV_{t−i}`. Log or square-root variants tame the skew.
  - Library: `arch_model(rv, mean="HAR", lags=[1, 5, 22], vol="constant")` (the `"constant"` volatility is accepted by the source though missing from the rendered list), or `statsmodels.api.OLS(...).fit(cov_type="HAC", cov_kwds={"maxlags": 22})` (Newey & West 1987). S/W.
- **Conditioning a strategy on volatility.**
  - **Vol-targeting** (Moreira & Muir 2017; Harvey et al. 2018): `size_t = min(cap, σ_target/σ̂_{t|t−1})`, with σ̂ forecast from information up to the decision only.
  - **Filters**: skip or shrink when forecast RV, VIX or the RV/IV ratio crosses a threshold (thresholds are decisions).
- **Evaluating clustering.**
  - P&L per unit of forecast vol, `z_t = P_t/σ̂_t`: is the edge more than vol exposure?
  - P&L by forecast-vol tercile, with causal tercile edges (§ 7).
  - A regression of P&L on σ̂ and on ΔVIX.
  - The drawdown of the vol-targeted curve against the raw curve.
  - W.

## 7. Regime detection

- **Markov switching** (Hamilton 1989).
  - `y_t = μ_{s_t} + σ_{s_t}·ε_t`, where `s_t ∈ {0..k−1}` is a Markov chain with transition matrix P; the expected duration of regime i is `1/(1 − p_ii)`.
  - The Hamilton filter gives the *filtered* `P(s_t | y_1..t)` and the *predicted* `P(s_{t+1} | y_1..t)`; the Kim smoother gives the *smoothed* `P(s_t | y_1..T)`.
  - statsmodels: "Filtered refers to an estimate of the probability at time t based on data up to and including time t"; smoothed uses "all the data in the sample".
  - Library: `MarkovRegression(endog, k_regimes=2, trend='c', switching_variance=True)` (also `MarkovAutoregression`), with results attributes `filtered_marginal_probabilities`, `predicted_marginal_probabilities`, `smoothed_marginal_probabilities` and `expected_durations`.
  - **Causal use.** Estimate the parameters on a window ending before t, then run `MarkovRegression(new_endog, ...).filter(params)` to get filtered probabilities with fixed parameters.
  - A label computed from day t's close conditions day t + 1 (`predicted_…`), not day t.
  - Pitfalls: local optima (`fit(search_reps=…)`); label switching between refits (order the regimes by variance); 2–3 regimes is the practical limit on daily data. W.
- **Gaussian HMM** (Rabiner 1989).
  - Multivariate features, e.g. [log return, log RV, ΔVIX]. Library: `hmmlearn.hmm.GaussianHMM(n_components=k, covariance_type="full", n_iter=…)`; choose k by `.bic(X)`.
  - **Trap.** `predict` is Viterbi over the whole sequence and `predict_proba` gives posteriors over the whole sequence (forward–backward): both look ahead. hmmlearn has no public forward-only method.
  - Filtered probabilities:
    - run the forward recursion `α_t ∝ (α_{t−1}·P) ⊙ b(x_t)` directly from `startprob_`, `transmat_`, `means_` and `covars_`; or
    - take the last row of `predict_proba(X[:t+1])`, since the smoothed probability at the final observation is the filtered one (O(T²), simple).
  - Parameters must also come from data before t. hmmlearn is in limited maintenance. W.
- **Offline change points.**
  - **PELT** (Killick, Fearnhead & Eckley 2012) minimises `Σ_segments cost + β·(#changes)` exactly, in linear expected time under conditions.
  - **Binary segmentation** (Scott & Knott 1974) is approximate and fast.
  - Library: `ruptures.Pelt(model="l2"|"l1"|"rbf", min_size=…, jump=…).fit(x).predict(pen=β)` and `ruptures.Binseg`, with β BIC-like (`≈ c·σ²·ln N`; review in Truong, Oudre & Vayatis 2020).
  - **Offline means hindsight.** Use it to describe history (when the edge changed, when the volatility level shifted). A causal variant re-runs on `x[:t]` and accepts a break only once it is d days old (detection delay). W.
- **BOCPD** (Adams & MacKay 2007).
  - The posterior over the run length r_t updates in two ways:
    - growth: `P(r_t = r+1, x_{1:t}) = P(r_{t−1} = r, x_{1:t−1})·π(x_t | r)·(1 − H(r))`;
    - change: `P(r_t = 0, x_{1:t}) = Σ_r P(r_{t−1} = r, x_{1:t−1})·π(x_t | r)·H(r)`.
  - The hazard `H = 1/λ` is constant, and a Normal–Gamma prior gives a Student-t predictive.
  - It is causal by construction, O(t) per step (truncate the run length).
  - Library: no maintained package (`bayesian_changepoint_detection` last released 0.2.dev1 in 2019); implement directly. W (or R).
- **Rule-based regimes.** These are cheap and explainable, and the operator's default lens. All known before the decision unless noted.
  - *India VIX bucket* at the previous close or at entry time.
  - *Trend*: spot against its n-day SMA of closes up to t−1.
  - *Realised-vol tercile* on RV up to t−1.
  - *Gap day*: `|ln(O_t/C_{t−1})| > k·σ̂_{t−1}`, known only after 09:15.
  - *Expiry day* (DTE 0) and *expiry week*.
  - *Event days* from an as-published calendar: RBI MPC decisions (the MPC meets at least four times a year by statute and in practice six), the Union Budget (normally 1 February; interim budgets in election years), general-election results, the US FOMC (felt as the next day's gap), holiday-adjacent sessions.
  - **Thresholds.** Bucket edges are either fixed levels (a decision) or expanding-window quantiles up to t−1. *Full-sample terciles are look-ahead.*
  - Unscheduled events cannot be tagged ex ante.
- **Conditional performance table, per regime label.**
  - Columns: days, active days, total P&L and share of total, mean, median, sd, Sharpe, win rate, PF, worst day, MDD within the regime, mean DTE.
  - Add the regime transition matrix and the mean regime duration.
  - Cells multiply fast (regime × DTE × weekday), so show the N per cell; the inference on many cells is in validation-and-overfitting.md. R for rule labels, W for model labels.
- **Pitfalls.** Regime models fitted to the same history the strategy is tuned on make every strategy look regime-aware. Hold out data, and only filtered, causal labels may feed a backtest (§ 11).

## 8. Options-specific analytics

- **Contract facts.** NSE index options are European and cash-settled. The final settlement price is the closing value of the underlying index on the last trading day, and positions settle T+1 (NSE contract specification). There is no early exercise, so European formulae apply.
- **Black–Scholes–Merton:**
  - `C = S·e^{−qT}·N(d₁) − K·e^{−rT}·N(d₂)`, `d₁ = [ln(S/K) + (r − q + σ²/2)T]/(σ√T)`, `d₂ = d₁ − σ√T`.
- **Black-76:**
  - `C = e^{−rT}·[F·N(d₁) − K·N(d₂)]`, `P = e^{−rT}·[K·N(−d₂) − F·N(−d₁)]`, `d₁ = [ln(F/K) + σ²T/2]/(σ√T)`.
  - It is BSM with `F = S·e^{(r−q)T}`.
  - Plain BS on spot with q = 0 ignores dividends and the basis. The listed index futures are monthly, so they do not share a weekly option's expiry.
  - **Practice: the implied forward per snapshot.** `F = K* + e^{rT}·(C(K*) − P(K*))` at the strike where |C − P| is smallest (Cboe's VIX method), using mids, then Black-76 with that F. It needs no dividend estimate.
  - India VIX uses the near- and next-month futures as the forward (per a secondary copy of NSE's white paper).
- **Inputs to the IV solver.**
  - *r*: **corrected 2026-10-29 by ENG-8:** the repo rate in force that day in `risk_free_rates`, not the header rate (§ 1). Rho is tiny at short tenors, so rate errors matter little.
  - *T*: **corrected 2026-10-29 by ENG-9:** years in **calendar time**, `milliseconds/(365·86,400,000)`, from the snapshot's own `timestamp_unix_ms` to the expiry instant: the expiry date's close in force (15:30 IST before 2026-08-03, 15:40 from then, and 15:30 for expiring index contracts from 2026-12-07), not a fixed 15:30. The alternative this reference weighed, trading time (remaining session minutes `/(A·375)`), was not chosen; it would have changed weekend theta and the IV of weeklies.
  - *Price*: the mid when bid > 0, ask > 0 and ask ≥ bid; otherwise unknown (rule 5). LTP only within a staleness window (a decision). Convert paise to rupees.
  - A price below discounted intrinsic, or above the no-arbitrage bound, has no IV: unknown, never clipped.
  - Use out-of-the-money options for the smile: puts for K < F, calls for K > F.
- **The solver.**
  - Jäckel's "Let's be rational" (2015) reaches machine precision in two iterations.
  - Library: `vollib.black.implied_volatility.implied_volatility(discounted_option_price, F, K, r, t, flag)`; greeks in `vollib.black.greeks.analytical`. Its *theta is per calendar day (/365) and vega per vol point (×0.01)*, verified in source.
  - The engine computes IV and Greeks in Rust (E); vollib is the reference oracle for tests (W).
- **Greeks per position.** `Δ_pos = Σ_legs side·qty·Δ_leg` (in index units; ₹ delta multiplies by F). Report gamma as ₹ per 1% move, `½Γ·(0.01F)²`, vega in ₹ per vol point and theta in ₹ per day, with the clock stated. G, at each fill and on the 300-second grid below.
- **P&L attribution over [t, t+Δ]:**
  - `ΔV = Δ·ΔF + ½Γ·ΔF² + Θ·Δt + ν·Δσ + vanna·ΔF·Δσ + ½·volga·Δσ² + ρ·Δr + residual`, with the Greeks taken at t.
  - Sum over short intervals to shrink the residual. A one-step daily attribution leaves a large residual near expiry, where gamma explodes. The build steps at 300 seconds, not 1 minute, because each read's IV carries the mid's noise and short steps sum it ([analytics-plan](../next/analytics-plan.md) §7).
  - Δσ per strike is *sticky-strike*; moneyness-based is *sticky-delta*. The convention changes the split between delta and vega (a decision).
  - Near expiry vega → 0 and IV is noisy, so report "vol" P&L with a coverage flag.
  - Show a stacked bar per day: delta, gamma, theta, vega, other, residual. G, when asked: the build's "other" is `execution`.
- **The delta-hedged identity.**
  - `dP&L ≈ ½Γ·S²·(σ²_realised − σ²_implied)·dt` (Bakshi & Kapadia 2003; Carr & Wu 2009).
  - A short-gamma book earns when realised < implied: this links strategy P&L to the variance risk premium.
- **IV vs RV and the VRP.**
  - `VRP_t = IV_t² − RV²_{t→T}` is ex post, because the realised leg is the future. It is valid for evaluation, never as a signal.
  - The ex-ante proxy `IV_t − RV_{t−h,t}` uses lagged RV only.
  - For NIFTY: India VIX (30-day, constant maturity) against realised vol over the next 30 calendar days. S/W.
- **IV rank and percentile.**
  - `IVR_t = (IV_t − min_{[t−L,t]} IV)/(max − min)` and `IVP_t = #{s ∈ [t−L, t): IV_s < IV_t}/L`, with L ≈ 252 sessions (a decision).
  - The nearest expiry's ATM IV has a mechanical DTE pattern (a weekly sawtooth, event days and weekends). Compute ranks on India VIX, or on ATM IV at matched DTE and a fixed snapshot time. S.
- **Smile within one expiry.**
  - Use ATM IV, the 25Δ risk reversal `σ(25Δc) − σ(25Δp)`, the butterfly `½(σ_25c + σ_25p) − σ_ATM`, and the slope of σ against `k = ln(K/F)` (or `k/(σ_ATM√T)`).
  - To smooth, fit raw SVI per snapshot (Gatheral 2004; arbitrage-free conditions in Gatheral & Jacquier 2014) with `scipy.optimize.least_squares`. S/W.
- **What one expiry per day cannot give.**
  - No term structure, calendar spread, forward vol or constant-maturity IV from the chain itself: India VIX is the only stored constant-maturity measure, and only for NIFTY.
  - No event-vol extraction from the term structure (only the same expiry before and after).
  - No backtest of rolls or next-expiry positions.
  - The nearest-expiry IV series jumps at each expiry change; the monthly-only indices' tenor runs to about a month.
  - India VIX cannot be recomputed from the archive, since that needs near and next month.

## 9. Benchmark-relative

- **Alpha and beta** (Jensen 1968).
  - `x_t = α + β·m_t + ε_t` on excess returns, with HAC standard errors (`statsmodels.api.OLS(x, add_constant(m)).fit(cov_type="HAC", cov_kwds={"maxlags": L})`); annualised α is `A·α`.
  - Library: `ep.alpha_beta(returns, factor_returns)`, `ep.roll_beta`; quantstats `greeks` and `rolling_greeks` give α and β.
- **Non-linear payoffs.**
  - Linear beta misleads for options. Add Treynor–Mazuy, `x = α + β·m + γ·m² + ε` (γ < 0 for short gamma), or Henriksson–Merton, `x = α + β·m + γ·max(−m, 0) + ε`.
  - Report up and down capture (`ep.up_capture`, `ep.down_capture`) and beta on up and down days separately.
- **The benchmark series.** For intraday strategies, use NIFTY's open-to-close session return as m_t; close-to-close mixes in the overnight gap the strategy never held.
- **Information ratio** (Goodwin 1998).
  - `IR = mean(r_p − r_b)/sd(r_p − r_b)·√A` (`qs.information_ratio`, not annualised there).
  - For option-income strategies the natural benchmark is cash, and then IR = Sharpe.
- **Correlations.** Daily P&L against NIFTY return, against |NIFTY return| (a short gamma book shows a negative correlation), and against ΔIndia VIX (a short vega book is negative). Rolling 63-day versions.
- **Across strategies.** For a user combining strategies on the platform: the correlation matrix of their daily P&L, and each strategy's contribution to the portfolio's ES.
- R (OLS with HAC: W).

## 10. Visualisations

| Chart | Shows | Built from | Note |
| --- | --- | --- | --- |
| Equity curve (₹, and % of K) | path of cumulative net P&L | D | gross-at-mid curve overlaid shows friction |
| Underwater curve | DD_t over time, episodes shaded | D (+ intraday from P) | annotate top-5 episodes with depth and days |
| Drawdown table | start, trough, recovery, depth, days | D | mark censored episodes |
| Monthly returns heatmap | year × month P&L | D | colour on ₹ or % of K, stated |
| Return histogram + normal overlay | skew, tails, flat-day mass | D (active days) | VaR/ES lines drawn on it |
| QQ plot | tail heaviness | D | normal and Student-t references |
| Rolling Sharpe / vol / beta (63 d) | stability of the edge | D, B | window stated; no annualised value from < 1 window |
| ACF / PACF of P&L and of P&L² | dependence, clustering | D | ±1.96/√N band |
| Omega curve | Ω(L) over thresholds | D | L in ₹ or % |
| MAE/MFE scatter | stop and target zones | P, T | colour winners and losers |
| Exit-efficiency histogram | final/MFE | P, T | |
| P&L by DTE, weekday, time of day | where the edge lives | T, D | N per bar; DTE × weekday heatmap |
| Average intraday P&L curve | when within the session P&L accrues | P | mean and interquartile band by minute |
| Cost waterfall | gross → spread → slippage → charges → net | T | per lot and total |
| Greeks attribution stack | delta, gamma, theta, vega, execution, residual per day | G output | residual shown, never hidden |
| Position Greeks time series | exposure through the day | E output | |
| Regime-shaded equity | equity with causal regime bands | D + labels | say "filtered" or "smoothed" in the legend |
| Conditional performance bars | P&L per regime, VIX bucket, event tag | D | N per cell |
| Conditional vol overlay | GARCH σ̂ or HAR forecast vs realised | M | out-of-sample segment marked |
| Volatility signature plot | RV against the sampling interval | M at 1 s | chooses Δ |
| IV vs RV spread, IV rank | richness of vol | M | ex post leg marked |
| Smile snapshot | IV against k with SVI fit | M chain | bid/ask IV whiskers |
| Kelly growth curve | g(f) against f with ½ and ¼ Kelly marked | T | |
| Monte Carlo fan chart | percentile bands of equity paths; MDD distribution | D | resampling per validation-and-overfitting.md |

## 11. Look-ahead traps in analytics (rule 6)

1. **Smoothed regime probabilities** (`smoothed_marginal_probabilities`, hmmlearn `predict_proba` and `predict`) use the future. Only filtered or predicted probabilities, from parameters estimated before t, may feed a strategy or a parameter search. A smoothed label may appear only in a post-mortem chart labelled "smoothed".
2. **Full-sample thresholds** (VIX or RV terciles, z-scores from full-sample mean and sd, IV rank with a window extending past t) leak. Use expanding or rolling windows ending before the decision.
3. **Parameters fitted on the whole sample** (GARCH, HAR, HMM, Markov switching) leak even when the state is filtered. Fit to t−1 (`arch` `fit(last_obs=…)`), filter forward, refit on a schedule.
4. **Offline change points** (PELT, binary segmentation) locate breaks with hindsight. They are for description; use BOCPD or delayed acceptance causally.
5. **Same-day information.** The day's RV, close, gap or VIX close is known only after it happens. A label from day t's close conditions t + 1, and the gap label is known only after the open.
6. **Ex-post VRP** (`IV_t² − RV²_{t→T}`) and the forward realised vol are evaluation quantities, never signals.
7. **Event calendars** must be as published before the event. Tagging "big move days" after the fact is hindsight.
8. **Fills and MTM** come from data at or after the decision. Spread-cost attribution uses the mid at fill time, not an earlier, better one.

## Sources

**Return construction, ratios, drawdowns**
- Sharpe, W. F. (1966). Mutual fund performance. *Journal of Business* 39(1), 119–138. Sharpe, W. F. (1994). The Sharpe ratio. *Journal of Portfolio Management* 21(1), 49–58. https://doi.org/10.3905/jpm.1994.409501
- Lo, A. W. (2002). The statistics of Sharpe ratios. *Financial Analysts Journal* 58(4), 36–52, eq. 20 (read from the full text). https://doi.org/10.2469/faj.v58.n4.2453
- Sortino, F. & van der Meer, R. (1991). Downside risk. *Journal of Portfolio Management* 17(4), 27–31. Sortino, F. & Price, L. (1994). Performance measurement in a downside risk framework. *Journal of Investing* 3(3), 59–64.
- Pezier, J. & White, A. (2008). The relative merits of alternative investments in passive portfolios. *Journal of Alternative Investments* 10(4), 37–49.
- Keating, C. & Shadwick, W. (2002). A universal performance measure. *Journal of Performance Measurement* 6(3), 59–84.
- Schwager, J. (2012). *Hedge Fund Market Wizards*. Wiley (Gain-to-Pain ratio).
- Young, T. W. (1991). Calmar ratio: a smoother tool. *Futures* 20(1), 40. Burke, G. (1994). A sharper Sharpe ratio. *Futures* 23(3) (unverified issue).
- Martin, P. & McCann, B. (1989). *The Investor's Guide to Fidelity Funds*. Wiley (Ulcer Index).
- Bacon, C. (2012). *Practical Risk-Adjusted Performance Measurement*. Wiley (Sterling, Burke, Ulcer, Martin and pain ratios collected).
- Chekhlov, A., Uryasev, S. & Zabarankin, M. (2005). Drawdown measure in portfolio optimization. *IJTAF* 8(1), 13–58. https://doi.org/10.1142/S0219024905002767
- Magdon-Ismail, M., Atiya, A., Pratap, A. & Abu-Mostafa, Y. (2004). On the maximum drawdown of a Brownian motion. *Journal of Applied Probability* 41(1), 147–161. https://doi.org/10.1239/jap/1077134674
- Tharp, V. K. (2008). *Van Tharp's Definitive Guide to Position Sizing*. IITM (SQN).

**Tail risk**
- Artzner, P., Delbaen, F., Eber, J.-M. & Heath, D. (1999). Coherent measures of risk. *Mathematical Finance* 9(3), 203–228. https://doi.org/10.1111/1467-9965.00068
- Rockafellar, R. T. & Uryasev, S. (2000). Optimization of conditional value-at-risk. *Journal of Risk* 2(3), 21–41. https://doi.org/10.21314/JOR.2000.038
- Acerbi, C. & Tasche, D. (2002). On the coherence of expected shortfall. *Journal of Banking & Finance* 26(7), 1487–1503. https://doi.org/10.1016/S0378-4266(02)00283-2
- Cornish, E. & Fisher, R. (1938). Moments and cumulants in the specification of distributions. *Revue de l'Institut International de Statistique* 5(4), 307–320. Zangari, P. (1996). A VaR methodology for portfolios that include options. *RiskMetrics Monitor*, Q1, 4–12. Favre, L. & Galeano, J.-A. (2002). Mean-modified value-at-risk optimization with hedge funds. *Journal of Alternative Investments* 5(2), 21–25.
- Maillard, D. (2012). A user's guide to the Cornish Fisher expansion. SSRN 1997178. https://ssrn.com/abstract=1997178
- Barone-Adesi, G., Giannopoulos, K. & Vosper, L. (1999). VaR without correlations for portfolios of derivative securities. *Journal of Futures Markets* 19(5), 583–602.

**Trades, streaks, sizing**
- Wald, A. & Wolfowitz, J. (1940). On a test whether two samples are from the same population. *Annals of Mathematical Statistics* 11(2), 147–162. https://doi.org/10.1214/aoms/1177731909
- Schilling, M. F. (1990). The longest run of heads. *College Mathematics Journal* 21(3), 196–207.
- Sweeney, J. (1996). *Maximum Adverse Excursion*. Wiley. Faith, C. (2007). *Way of the Turtle*. McGraw-Hill (edge ratio).
- Perold, A. (1988). The implementation shortfall: paper versus reality. *Journal of Portfolio Management* 14(3), 4–9.
- Kelly, J. L. (1956). A new interpretation of information rate. *Bell System Technical Journal* 35(4), 917–926. https://doi.org/10.1002/j.1538-7305.1956.tb03809.x
- Thorp, E. O. (2006). The Kelly criterion in blackjack, sports betting and the stock market. In *Handbook of Asset and Liability Management* vol. 1, Elsevier. MacLean, L., Thorp, E. & Ziemba, W. (eds.) (2011). *The Kelly Capital Growth Investment Criterion*. World Scientific.
- Vince, R. (1990). *Portfolio Management Formulas*; (1992). *The Mathematics of Money Management*. Wiley. Feller, W. (1968). *An Introduction to Probability Theory and Its Applications* vol. 1, 3rd ed., ch. XIV.

**Distribution and dependence**
- Jarque, C. & Bera, A. (1987). *International Statistical Review* 55(2), 163–172. Shapiro, S. & Wilk, M. (1965). *Biometrika* 52(3–4), 591–611. Anderson, T. & Darling, D. (1954). *JASA* 49(268), 765–769.
- Ljung, G. & Box, G. (1978). *Biometrika* 65(2), 297–303. McLeod, A. & Li, W. (1983). *Journal of Time Series Analysis* 4(4), 269–273. Tsay, R. (2010). *Analysis of Financial Time Series*, 3rd ed. Wiley.
- Dickey, D. & Fuller, W. (1979). *JASA* 74(366), 427–431. Kwiatkowski, D., Phillips, P., Schmidt, P. & Shin, Y. (1992). *Journal of Econometrics* 54(1–3), 159–178. Newey, W. & West, K. (1987). *Econometrica* 55(3), 703–708.

**Volatility**
- Engle, R. (1982). *Econometrica* 50(4), 987–1007. Bollerslev, T. (1986). *Journal of Econometrics* 31(3), 307–327. Glosten, L., Jagannathan, R. & Runkle, D. (1993). *Journal of Finance* 48(5), 1779–1801. Nelson, D. (1991). *Econometrica* 59(2), 347–370.
- Hansen, P. & Lunde, A. (2005). A forecast comparison of volatility models: does anything beat a GARCH(1,1)? *Journal of Applied Econometrics* 20(7), 873–889. Hansen, P. & Lunde, A. (2005). A realized variance for the whole day based on intermittent high-frequency data. *Journal of Financial Econometrics* 3(4), 525–554.
- Andersen, T., Bollerslev, T., Diebold, F. & Labys, P. (2000). Great realizations. *Risk* 13, 105–108; (2003). Modeling and forecasting realized volatility. *Econometrica* 71(2), 579–625. Andersen, T. & Bollerslev, T. (1997). Intraday periodicity and volatility persistence. *Journal of Empirical Finance* 4(2–3), 115–158.
- Lo, A. & MacKinlay, A. C. (1990). An econometric analysis of nonsynchronous trading. *Journal of Econometrics* 45(1–2), 181–211.
- Zhang, L., Mykland, P. & Aït-Sahalia, Y. (2005). A tale of two time scales. *JASA* 100(472), 1394–1411. Barndorff-Nielsen, O., Hansen, P., Lunde, A. & Shephard, N. (2008). Designing realized kernels. *Econometrica* 76(6), 1481–1536. Barndorff-Nielsen, O. & Shephard, N. (2004). Power and bipower variation. *Journal of Financial Econometrics* 2(1), 1–37.
- Liu, L., Patton, A. & Sheppard, K. (2015). Does anything beat 5-minute RV? *Journal of Econometrics* 187(1), 293–311. https://doi.org/10.1016/j.jeconom.2015.02.008
- Corsi, F. (2009). A simple approximate long-memory model of realized volatility. *Journal of Financial Econometrics* 7(2), 174–196.
- Moreira, A. & Muir, T. (2017). Volatility-managed portfolios. *Journal of Finance* 72(4), 1611–1644. Harvey, C. et al. (2018). The impact of volatility targeting. *Journal of Portfolio Management* 45(1), 14–33.

**Regimes and change points**
- Hamilton, J. (1989). A new approach to the economic analysis of nonstationary time series and the business cycle. *Econometrica* 57(2), 357–384. Rabiner, L. (1989). A tutorial on hidden Markov models. *Proceedings of the IEEE* 77(2), 257–286.
- Killick, R., Fearnhead, P. & Eckley, I. (2012). Optimal detection of changepoints with a linear computational cost. *JASA* 107(500), 1590–1598. Scott, A. & Knott, M. (1974). *Biometrics* 30(3), 507–512. Truong, C., Oudre, L. & Vayatis, N. (2020). Selective review of offline change point detection methods. *Signal Processing* 167, 107299.
- Adams, R. & MacKay, D. (2007). Bayesian online changepoint detection. arXiv:0710.3742. https://arxiv.org/abs/0710.3742

**Options**
- Black, F. & Scholes, M. (1973). *Journal of Political Economy* 81(3), 637–654. Black, F. (1976). The pricing of commodity contracts. *Journal of Financial Economics* 3(1–2), 167–179.
- Jäckel, P. (2015). Let's be rational. *Wilmott* 2015(75), 40–53. Gatheral, J. (2004). A parsimonious arbitrage-free implied volatility parameterization (SVI), Global Derivatives. Gatheral, J. & Jacquier, A. (2014). Arbitrage-free SVI volatility surfaces. *Quantitative Finance* 14(1), 59–71.
- Bakshi, G. & Kapadia, N. (2003). Delta-hedged gains and the negative market volatility risk premium. *RFS* 16(2), 527–566. Carr, P. & Wu, L. (2009). Variance risk premiums. *RFS* 22(3), 1311–1341.
- Cboe, VIX methodology white paper (forward from put–call parity) (link unverified).
- Jensen, M. (1968). *Journal of Finance* 23(2), 389–416. Treynor, J. & Mazuy, K. (1966). Can mutual funds outguess the market? *HBR* 44(4), 131–136. Henriksson, R. & Merton, R. (1981). *Journal of Business* 54(4), 513–533. Goodwin, T. (1998). The information ratio. *FAJ* 54(4), 34–43.

**Indian market facts**
- NSE, index option contract specification (European, cash-settled, closing index value): https://www.nseindia.com/static/products-services/equity-derivatives-bank-nifty-option-contract-specification-monthly
- NSE, India VIX: https://nseindia.com/products/content/equities/indices/india_vix.htm (the futures-as-forward detail is from a secondary copy of the white paper).
- SEBI weekly-expiry limit from 20 November 2024, and the Tuesday/Thursday expiry rule (circular SEBI/HO/MRD/MRD-TPD-1/P/CIR/2025/76): https://www.business-standard.com/markets/news/sebi-limits-equity-derivatives-expiry-to-tuesdays-and-thursdays-125052601285_1.html ; https://www.share.market/buzz/insights/weekly-expiry-days-in-indian-fo-markets/
- STT changes in the Finance Bill 2026 (secondary): https://www.taxtmi.com/tmi_notes?id=2401 ; https://www.icicidirect.com/ilearn/futures-and-options/articles/stt-changes-in-budget-2026-what-f-o-traders-should-know
- tickvault, `~/PROJECTS/market_data_dwndr/backend/app/kite/external_rate.py` and `kite/login.py` (the risk-free rate is a decimal from a percent source, with an env fallback).

**Library documentation and source (checked 2026-10-29)**
- statsmodels: https://www.statsmodels.org/stable/stats.html ; https://www.statsmodels.org/stable/generated/statsmodels.tsa.regime_switching.markov_regression.MarkovRegression.html ; filtered vs smoothed: https://www.statsmodels.org/stable/examples/notebooks/generated/markov_autoregression.html ; source of `markov_switching.py`, `diagnostic.py`, `sandbox/stats/runs.py`, `tsa/stattools`.
- arch: https://arch.readthedocs.io/en/latest/univariate/introduction.html ; source of `arch/univariate/volatility.py` (GARCH class docstring) and `mean.py` (HARX lags).
- hmmlearn: https://hmmlearn.readthedocs.io/en/latest/api.html ; https://github.com/hmmlearn/hmmlearn (limited-maintenance note).
- ruptures: https://centre-borelli.github.io/ruptures-docs/user-guide/detection/pelt/
- vollib: https://github.com/vollib/py_vollib (source `vollib/black/greeks/analytical.py`, `vollib/black/implied_volatility.py`).
- quantstats: https://github.com/ranaroussi/quantstats (source `quantstats/stats.py`). empyrical-reloaded: https://github.com/stefan-jansen/empyrical-reloaded. riskfolio-lib: https://github.com/dcajasn/Riskfolio-Lib (source `riskfolio/src/RiskFunctions.py`).
- scipy: https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.anderson.html ; https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.shapiro.html

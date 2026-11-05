# Validation and overfitting: a reference

**Status: reference, researched 2026-10-29 by a research agent for the planning of the engine's analytics. Facts from outside; the decisions that use them are in [decisions.md](../decisions.md).**

## How to use this

Each method below says what question it answers, its exact formula, what it needs from a backtest, what it returns, how its output is usually read, where it misleads, and which maintained library implements it (names checked against the current docs or source on 2026-10-29: arch 8.0.0, statsmodels 0.15 docs, SciPy 1.18 docs, scikit-learn 1.9.1, skfolio 1.12.2, statrs 0.19.1). "Rust per run" means O(T) or O(T·L) arithmetic cheap enough to compute at the end of every backtest; "end of sweep" means it needs every trial of a parameter sweep; "Python on demand" means resampling or re-running the engine, for the analytics worker. Nothing here is a decision: thresholds are the ones the literature uses, and which ones the platform shows is the operator's call. Anything not checked against a primary source is marked **(unverified)**. Numbers in examples that are not quoted from a paper were computed by this agent with Python's `statistics.NormalDist` and are labelled as such.

**Notation.** `r_t`, t = 1..T: the per-period P&L or return series (normally one value per session). `r̄`, `σ̂`: sample mean and standard deviation. `SR̂ = r̄ / σ̂` at the data's own frequency (never annualised inside a formula). `γ̂3`: skewness. `γ̂4`: **non-excess** kurtosis (3 for a normal; `scipy.stats.kurtosis` returns excess kurtosis unless `fisher=False`). `q`: periods per year. `Φ`: standard normal CDF; `Z⁻¹`: its inverse. `γ = 0.5772156649` (Euler–Mascheroni), `e` Euler's number. N or K: number of trials.

## Summary

| Method | Question | Inputs | Where it runs | Library |
| --- | --- | --- | --- | --- |
| t-test of mean P&L with Newey–West (HAC) errors | Is the mean daily P&L above zero? | daily P&L | Rust per run | statsmodels `OLS(...).fit(cov_type='HAC')` |
| Wilcoxon signed-rank | Is the P&L distribution centred above zero (if symmetric)? | daily P&L | Python on demand | `scipy.stats.wilcoxon` |
| Sign / binomial test, win-rate interval | Is the win rate above p0? | trade list or daily P&L | the test in Python after every run (`sign_tests`), the interval in Rust per run (`win_rate_ci`) | `scipy.stats.binomtest`, `statsmodels...sign_test` |
| Sign-flip permutation test | Is mean P&L > 0 without a normal approximation? | daily P&L | Python on demand | `scipy.stats.permutation_test` |
| Market permutation, random-entry null | Does the entry rule add value beyond the instrument and holding pattern? | engine re-runs | Python on demand (drives the engine) | none: implement |
| Sharpe standard errors (Lo; Mertens/Opdyke), Lo annualisation | How precise is SR̂; what is the annual SR under autocorrelation? | daily P&L | Rust per run | implement (~15 lines) |
| PSR, MinTRL | P(true SR > SR*)? How long a record is needed? | daily P&L | Rust per run | implement (~15 lines) |
| Ledoit–Wolf test of two Sharpe ratios | Do two strategies' SRs differ? | two synchronous daily series | Python on demand | implement (~60 lines) on `arch.bootstrap.CircularBlockBootstrap` |
| Bonferroni, Holm, BH, BY | Which of m trials survive multiple testing? | p-values of all trials | end of sweep | `statsmodels.stats.multitest.multipletests`, `scipy.stats.false_discovery_control` |
| Harvey–Liu haircut Sharpe | What is SR̂ worth after N tests? | SR̂, T, N, all p-values | end of sweep | implement (~30 lines) |
| False Strategy Theorem, Deflated Sharpe Ratio, effective N | Is the best of N trials more than luck? | SR̂ of every trial; trials' daily series for N̂ | end of sweep (Rust) | implement (~20 lines) |
| Minimum Backtest Length | Is the history long enough for N trials? | N, years of data | end of sweep | implement (~5 lines) |
| White Reality Check, Hansen SPA | Does any trial beat the benchmark? | T×K daily P&L of all trials | Python on demand | `arch.bootstrap.SPA`, `arch.bootstrap.RealityCheck` |
| Romano–Wolf StepM, Model Confidence Set | Which trials beat the benchmark; which set holds the best? | T×K daily P&L | Python on demand | `arch.bootstrap.StepM`, `arch.bootstrap.MCS` |
| PBO by CSCV, degradation, P(loss) | Is the selection process overfit? | T×N matrix of all trials | end of sweep (Rust feasible) | implement (~50 lines) |
| Plateau, sensitivity heatmap, neighbour robustness | Is the chosen point a peak or a plateau? | sweep grid results | end of sweep (Rust) | implement |
| Noise injection, timing jitter, cost stress | Does the result survive small perturbations? | engine re-runs | Python on demand | implement |
| Hold-out, walk-forward (anchored, rolling), WFE | Does the selection rule work forward in time? | per-window engine runs | Python on demand | windows: implement; index splitters `sklearn...TimeSeriesSplit`, `skfolio...WalkForward` |
| Purged k-fold with embargo, CPCV | OOS performance distribution without leakage | trade intervals; per-split runs | Python on demand | `skfolio.model_selection.CombinatorialPurgedCV` |
| Block bootstraps and block length | Confidence interval of every headline metric | daily P&L | Python on demand | `arch.bootstrap.StationaryBootstrap`, `CircularBlockBootstrap`, `MovingBlockBootstrap`, `optimal_block_length` |
| Trade-sequence Monte Carlo, risk of ruin | Distribution of drawdown and ruin | trade list, capital base, sizing rule | Rust per run (seeded) | implement |

## 1. Hypothesis tests on a strategy's returns

**t-test of mean daily P&L with Newey–West (HAC) standard errors.**
- Question: is E[r_t] > 0, allowing for autocorrelation and heteroskedasticity?
- Formula: `γ̂_j = (1/T) Σ_{t=j+1..T} (r_t − r̄)(r_{t−j} − r̄)`; Bartlett long-run variance `Ω̂ = γ̂_0 + 2 Σ_{j=1..L} (1 − j/(L+1)) γ̂_j`; `t = r̄ / sqrt(Ω̂/T)`, compared with N(0,1). Lag L: Newey & West (1994) give an automatic plug-in; the rule of thumb `floor(4 (T/100)^(2/9))` is widely quoted as theirs (unverified against the paper); for T = 68 it gives 3.
- Inputs: daily P&L. Outputs: t, one-sided p, HAC confidence interval of the mean.
- Reading: |t| > 1.96 two-sided at 5% for a single, pre-specified test; after a search the hurdle rises (section 3).
- Pitfalls: asymptotic, so size is distorted at T ≈ 60; heavy left tails (short-option P&L: many small gains, rare large losses) make a significant t possible before the first tail event has been sampled; a session with no trade is a genuine 0 and stays in the series, a session missing from the archive is a gap and is excluded and reported, never zero-filled (RULES rule 5).
- Implementation: `statsmodels.api.OLS(r, np.ones(T)).fit(cov_type='HAC', cov_kwds={'maxlags': L, 'use_correction': True})`; `kernel` defaults to Bartlett (`'uniform'` is the alternative); `maxlags` is required. Rust per run (O(T·L)).

**Wilcoxon signed-rank test.**
- Question: is the distribution of r_t symmetric about a point above zero?
- Formula: drop or treat zeros, rank |r_t|, `W+ = Σ ranks of positive r_t`; without ties `E[W+] = n(n+1)/4`, `Var[W+] = n(n+1)(2n+1)/24`.
- Pitfalls: it tests the pseudo-median under symmetry, not the mean; for skewed P&L it can reject in favour of a strategy whose mean is negative, so it complements the HAC t-test and is never the headline; zero handling changes the answer for intraday strategies with many flat sessions; independence is assumed.
- Implementation: `scipy.stats.wilcoxon(x, zero_method='wilcox'|'pratt'|'zsplit', alternative='greater', method='auto')` (`'auto'` is exact for n ≤ 50 without ties). Python on demand.

**Sign test and binomial test of the win rate.**
- Question: is P(win) above p0? Formula: with k wins in n non-zero outcomes, `p = P[Binomial(n, p0) ≥ k]`.
- Reading: p0 = 0.5 tests the median of daily P&L, not profitability; a win rate is only meaningful against the break-even rate `|avg loss| / (avg win + |avg loss|)`, which is itself estimated from the same trades. Report the win rate with a Clopper–Pearson interval.
- Pitfalls: trades on the same session or overlapping in time are not independent; costs must be inside the P&L whose sign is counted.
- Implementation: `scipy.stats.binomtest(k, n, p=0.5, alternative='greater')`, `.proportion_ci(confidence_level=0.95, method='exact')`; `statsmodels.stats.descriptivestats.sign_test(samp, mu0=0)` discards values equal to mu0. As built: the test is the worker's `sign_tests` analysis with `scipy`, and `win_rate_ci` is Rust's, whose distributions are written directly.

**Permutation tests.**
- Sign-flip test of the mean: under H0 that r_t is symmetric about 0, flip each sign at random B times; `p = (1 + #{stat* ≥ stat}) / (B + 1)`. Same symmetry and independence assumptions as Wilcoxon. `scipy.stats.permutation_test(data, statistic, permutation_type='samples', n_resamples=9999, alternative='greater', rng=seed)`; SciPy adds one to numerator and denominator for randomised tests; that a single sample with `'samples'` flips signs is from memory of the docs (unverified).
- Market permutation (Masters 2018, ch. 7; Aronson 2006): permute the underlying's price changes to destroy any time structure, rebuild price paths, re-run the whole strategy including its optimisation, and place the real statistic in the permutation distribution. It answers "could the search have found this much in structureless data?". For option chains it does not transfer directly: permuting spot breaks the chain's consistency (strikes, premiums, implied volatility); feasible variants permute whole sessions for strategies whose state resets daily (which tests nothing about intraday timing). No off-the-shelf implementation; Python on demand driving the engine.

**Random-entry (null-strategy) benchmark.**
- Question: does the entry signal add value over simply holding the same structure for the same time?
- Construction: B null strategies with the real run's trade count, holding times drawn from the real trades' holding-time distribution, the same legs and selection rule (moneyness offset, expiry choice), the same sizing, cost model and session constraints, but entry seconds drawn uniformly from the admissible entry times; run through the same engine (no look-ahead, same gaps); `p = (1 + #{null ≥ real}) / (B + 1)`.
- Reading: a short straddle earns whatever premium the structure earns at any entry time; "beats random entry" isolates timing skill, "profitable" is a separate question, so report both.
- Pitfalls: the null must respect the same constraints or it is a straw man; seeds and B are recorded. Implement directly; Python on demand.

## 2. Sharpe-ratio inference

**Lo (2002): standard error and annualisation.**
- IID: `√T (SR̂ − SR) → N(0, 1 + SR²/2)`, so `SE(SR̂) ≈ sqrt((1 + SR̂²/2)/T)`; 95% interval `SR̂ ± 1.96·SE`. Non-IID (stationary): a GMM estimator with a HAC covariance gives `SE = sqrt(V_GMM / T)` (Lo's equations 14–15).
- Annualisation under autocorrelation: `SR(q) = η(q)·SR`, `η(q) = q / sqrt(q + 2 Σ_{k=1..q−1} (q − k) ρ_k)`, ρ_k the k-th autocorrelation of r_t; √q only when every ρ_k = 0. Lo's Table 2 (AR(1)): q = 12 gives 3.46 at ρ = 0 and 2.88 at ρ = 0.2. He reports hedge-fund Sharpe ratios overstated by more than 65% by the √q rule.
- Pitfalls: q is the count of trading sessions per year in the data (or a configured value), never an assumed 252 (RULES rule 7); excess return needs a configured risk-free rate, otherwise label the figure "Sharpe of P&L, no risk-free deduction". Implement directly; Rust per run.

**Mertens (2002), generalised by Christie (2005) and Opdyke (2007).**
- `Var(SR̂) ≈ (1 + SR²/2 − γ3·SR + (γ4 − 3)/4·SR²)/T = (1 − γ3·SR + (γ4 − 1)/4·SR²)/T`. Bailey & López de Prado (2012) use `σ̂_SR = sqrt((1 − γ̂3·SR̂ + (γ̂4 − 1)/4·SR̂²)/(T − 1))` and report Opdyke's result that the expression holds for stationary ergodic returns, not only IID.
- Negative skew and fat tails widen the interval: a short-premium strategy with the same SR̂ deserves less confidence than a symmetric one. Skewness and kurtosis are themselves noisy at T ≈ 60; Bailey & López de Prado suggest a lower bound for γ̂3 and an upper bound for γ̂4 when in doubt. Implement directly; Rust per run.

**Probabilistic Sharpe Ratio (PSR).**
- Formula (Bailey & López de Prado 2012, eq. 11): `PSR(SR*) = Φ[ (SR̂ − SR*)·sqrt(T − 1) / sqrt(1 − γ̂3·SR̂ + (γ̂4 − 1)/4·SR̂²) ]`, SR̂ and SR* at the data frequency.
- Output: the probability that the true SR exceeds the benchmark SR*. Reading: the paper reads `PSR(0) > 0.95` as evidence, at 95% confidence, that the true SR exceeds 0.
- Refinement (López de Prado, Lipton & Zoonekynd 2025, from the paper's replication code `functions.py`; the paper itself could not be fetched, SSRN returned 403): the variance is evaluated at the null SR0 with T, and corrected for AR(1) autocorrelation ρ: `V = (a − b·γ3·SR0 + c·(γ4 − 1)/4·SR0²)/T` with `a = 1 + 2ρ/(1 − ρ)`, `b = 1 + ρ/(1 − ρ) + ρ²/(1 − ρ²)`, `c = 1 + 2ρ²/(1 − ρ²)`, and `PSR = Φ((SR̂ − SR0)/sqrt(V))`. The same paper adds power, the probability of a false discovery and multiple-testing adjustments.
- Pitfalls: asymptotic (the 2012 paper warns the moments need more than about 30 observations); with ρ ignored, positively autocorrelated P&L overstates PSR. Implement directly; Rust per run.

**Minimum Track Record Length (MinTRL).**
- Formula (2012, eq. 13): `MinTRL = 1 + (1 − γ̂3·SR̂ + (γ̂4 − 1)/4·SR̂²)·(Z_α / (SR̂ − SR*))²`, in observations, not years.
- Reading: a record shorter than MinTRL cannot show SR > SR* at confidence 1 − α. Paper example: daily IID normal returns need 2.73 years for an annualised SR of 2 to beat 1 at 95%.
- Computed here (q = 250 illustrative, α = 0.05 one-sided): an annualised SR of 2 against 0 needs about 171 sessions with normal returns and about 219 with γ3 = −2, γ4 = 10. With the archive's 55–68 sessions (2026-07-23 to 2026-10-28, [the survey](../../market_data/reports/2026-10-28/archive-survey.md)), PSR(0) ≥ 0.95 under normality needs an annualised SR of at least about 3.21 at T = 68 and 3.58 at T = 55 (corrected 2026-11-04: first worked with T where eq. 11 has T − 1). Most results will honestly read "track record too short", and the platform should show that instead of a p-value that looks decisive. Rust per run.

**Ledoit & Wolf (2008): difference of two Sharpe ratios.**
- Question: H0 `SR_1 = SR_2` for two strategies on the same sessions.
- Formula: `υ = (μ1, μ2, γ1, γ2)` with `γi = E[r_i²]`; `Δ = f(υ) = a/sqrt(c − a²) − b/sqrt(d − b²)`; `∇f = (c/(c − a²)^{3/2}, −d/(d − b²)^{3/2}, −a/(2(c − a²)^{3/2}), b/(2(d − b²)^{3/2}))`; `s(Δ̂) = sqrt(∇f′ Ψ̂ ∇f / T)`, Ψ̂ a HAC estimate (prewhitened QS kernel) of the covariance of `(r1, r2, r1², r2²)`.
- Recommended inference: a studentised circular block bootstrap of the return pairs, declaring a difference when 0 lies outside the interval; block size by calibration (their Algorithm 3.1, candidate b ∈ {1, 2, 4, 6, 8, 10}). The authors recommend the bootstrap over the HAC test for time-series data in practice.
- Pitfalls: low power: O'Connor (2024) shows Sharpe-difference tests at realistic lengths often have power so low that conclusions are unreliable; with ~60 sessions, "no significant difference" is the expected outcome even when one strategy is better. No maintained Python implementation found; implement directly (~60 lines) with `arch.bootstrap.CircularBlockBootstrap`. Python on demand.

## 3. Multiple testing and data snooping

**Classical adjustments.** With p-values sorted `p(1) ≤ … ≤ p(m)`:
- Bonferroni (FWER): `p̃(i) = min(m·p(i), 1)`. Šidák (FWER, independence): `p̃ = 1 − (1 − p)^m`.
- Holm (FWER, any dependence; Holm 1979): `p̃(i) = max_{j ≤ i} min((m − j + 1)·p(j), 1)`.
- Benjamini–Hochberg (FDR, independence or positive dependence; 1995): reject H(1)…H(k), `k = max{i : p(i) ≤ i·q/m}`.
- Benjamini–Hochberg–Yekutieli (FDR, any dependence; Benjamini & Yekutieli 2001): the same with `q / (m·c(m))`, `c(m) = Σ_{j=1..m} 1/j`. Harvey & Liu (2015) work through m = 6, p = (0.005, 0.009, 0.0128, 0.0135, 0.045, 0.06): Bonferroni keeps 1, Holm 2, BHY 4 at 5%.
- Implementation: `statsmodels.stats.multitest.multipletests(pvals, alpha=0.05, method=...)` with `'bonferroni'`, `'sidak'`, `'holm'`, `'fdr_bh'`, `'fdr_by'`; its default is `method='hs'` (Holm–Šidák), so always pass the method. `scipy.stats.false_discovery_control(ps, method='bh'|'by')` returns adjusted p-values. End of sweep; cheap anywhere.
- Pitfalls: needs a valid p-value for every trial (HAC or bootstrap, not the naive t); sweep trials are highly correlated, which makes Bonferroni and BY very conservative; m must count every trial on the same idea and data, including reruns, abandoned sweeps and other users' trials (BLdP 2014 call hidden trials the "file drawer").

**Harvey, Liu & Zhu (2016) hurdle.** From 316 published US-equity factors and a model allowing correlated tests and unpublished trials, a new factor needs a t-statistic above 3.0 rather than the usual 2.0. A literature-specific calibration, useful as a sanity bar for a single headline t, not a universal constant.

**Harvey & Liu (2015) haircut Sharpe ratio.**
- Procedure: `t = SR̂·√T` (SR̂ at data frequency), `p_S = P(|t_{T−1}| > t)`; adjust to p_M across N tests (Bonferroni, Holm or BHY, which they advocate); invert to `t_M`, `HSR = t_M/√T`, `haircut = 1 − HSR/SR̂`. Under independence `p_M = 1 − (1 − p_S)^N`. For Holm and BHY the other tests' p-values are needed: HL simulate them from the HLZ model; the platform can take them from its own trial ledger. There a two-sided p would let a heavily losing trial rank ahead of the best and shrink its multiplier (at T = 70, ten trials at SR −0.30 move BHY's held Sharpe from 0.000 to 0.135), so each is taken as `min(1, 2·P(t_{T−1} > t))`: the two-sided p for a trial ahead of zero, 1 for a loser.
- Example (theirs): 240 months, annualised SR 0.75: p_S = 0.0008; with N = 200, p_M = 0.15 and HSR = 0.32, a haircut of about 60%. The haircut is non-linear: often over 50% for annualised SR below 0.4, at most 25% above 1.0.
- Pitfalls: assumes IID normal returns (their caveat for option-like skew); their MATLAB program takes the returns' autocorrelation as an input and corrects the Sharpe ratio for it. Implement directly (~30 lines) with `multipletests` and `scipy.stats.t`; end of sweep.

**False Strategy Theorem and the Deflated Sharpe Ratio.**
- Theorem (Bailey & López de Prado 2014; stated as the False Strategy Theorem in López de Prado & Lewis 2019 and López de Prado & Bailey 2021): for K IID `SR̂_k ~ N(0, V[{SR̂_k}])`, `E[max_k SR̂_k] ≈ sqrt(V)·((1 − γ)·Z⁻¹[1 − 1/K] + γ·Z⁻¹[1 − 1/(K·e)])`. With V = 1 (computed here): 1.575 at K = 10 (the 2014 Notices paper quotes 1.57), 2.531 at K = 100, 3.255 at K = 1,000; upper bound `sqrt(2 ln K)`. No SR threshold rejects a false strategy once K is large enough.
- DSR: `SR̂0 = sqrt(V[{SR̂_n}])·((1 − γ)·Z⁻¹[1 − 1/N] + γ·Z⁻¹[1 − 1/(N·e)])`, `DSR = PSR(SR̂0)`, with V the variance across the trials' estimated SRs (same frequency as SR̂) and N the number of independent trials. Paper example, reproduced here: N = 100, V = ½ annualised (÷250 daily), T = 1,250, γ̂3 = −3, γ̂4 = 10, annualised SR̂ = 2.5 gives SR̂0 ≈ 0.1132 (daily) and DSR ≈ 0.9004 < 0.95. Reading: DSR > 0.95 rejects H0 SR = 0 at 5% after the search.
- Effective N: BLdP (2014, A.3) `N̂ = ρ̄ + (1 − ρ̄)·M` for M trials of average pairwise correlation ρ̄ (with the warning that the correlation matrix is ill-conditioned when T < M(M − 1)/2); López de Prado & Lewis (2019) cluster the trials' correlation matrix (ONC), form minimum-variance cluster returns, and take K = number of clusters and V from the clusters' annualised SRs rescaled to the selected strategy's frequency.
- Pitfalls: needs the SR of every trial, not just the best; N̂ and V are "meta-research variables" that only a complete trial ledger can supply. Implement directly (~20 lines); end of sweep, in Rust.

**Minimum Backtest Length (Bailey, Borwein, López de Prado & Zhu 2014).** `MinBTL ≈ (((1 − γ)·Z⁻¹[1 − 1/N] + γ·Z⁻¹[1 − 1/(N·e)]) / E[max_N])² < 2 ln N / E[max_N]²` years, E[max_N] the annualised in-sample SR to be avoided by chance. Their example: with 5 years of data, no more than 45 independent configurations before an annualised IS SR of 1 is expected from noise. A necessary, not sufficient, condition. End of sweep.

**White's Reality Check (2000) and Hansen's SPA (2005).**
- Question: does any of K strategies beat a benchmark (zero P&L, or a reference strategy), accounting for the search?
- RC: `d_{k,t}` = performance of k minus benchmark at t; `V = max_k √n·d̄_k`; stationary-bootstrap `V*_b = max_k √n·(d̄*_{k,b} − d̄_k)`; `p = #{V* > V}/B`; H0 `max_k E[d_k] ≤ 0`.
- SPA: studentised `T = max(max_k √n·d̄_k/ω̂_k, 0)`; the "consistent" p-value re-centres only models with `d̄_k ≥ −sqrt(ω̂_k²/n · 2 log log n)`, so poor and irrelevant alternatives stop diluting power; "lower" never re-centres a model worse than the benchmark, "upper" always re-centres (the RC choice).
- Implementation: `arch.bootstrap.SPA(benchmark, models, block_size=None, reps=1000, bootstrap='stationary', studentize=True, nested=False, *, seed=None)`; `.compute()`, `.pvalues` (lower, consistent, upper), `.better_models(pvalue, pvalue_type)`, `.critical_values(pvalue)`; `arch.bootstrap.RealityCheck` is the RC. arch works on **losses** (smaller is better): pass `−P&L`. `block_size=None` uses √T; set it from `optimal_block_length`. Python on demand. **Checked 2026-11-04 against arch 8.0's source:** `studentize` never reaches SPA's p-values, since `compute()` compares raw maxima, so `SPA.pvalues` are not Hansen's studentised statistic and a noisy trial can hide a real edge; the worker writes that statistic directly on arch's bootstrap. `RealityCheck` is unstudentised by definition, so its `upper` p-value is right.

**Romano & Wolf (2005) StepM and the Model Confidence Set.**
- StepM: stepwise, controls FWER while identifying *all* strategies that beat the benchmark (more powerful than single-step RC/SPA). `arch.bootstrap.StepM(benchmark, models, size=0.05, block_size=None, reps=1000, bootstrap='stationary', studentize=True, nested=False, *, seed=None)`; `.compute()`, `.superior_models`. In arch 8.0 it compares raw means whatever `studentize` says: valid, but the less powerful form, and to be labelled so.
- MCS (Hansen, Lunde & Nason 2011): the set of models containing the best with probability ≥ 1 − size. `arch.bootstrap.MCS(losses, size, reps=1000, block_size=None, method='R'|'max', bootstrap='stationary', *, seed=None)`; `.included`, `.excluded`, `.pvalues`.
- Pitfalls (all four): need a synchronous T×K matrix of per-session P&L for every trial; with T ≈ 60 power is low; they answer "does any (which) trial beat the benchmark", not "is the selected one as good as it looks" (that is DSR and PBO). Record reps, block size and seed.

**Further reading, not summarised in detail.** Harvey & Liu (2020) calibrate Type I and Type II errors together with a double bootstrap and find current methods lack power to detect good managers. Paleologo's Rademacher Anti-Serum (*The Elements of Quantitative Investing*, Wiley, ch. 8) is a non-asymptotic haircut valid for many correlated strategies (unverified: book not read).

## 4. Backtest overfitting

**Probability of Backtest Overfitting (PBO) by Combinatorially Symmetric Cross-Validation (CSCV)** (Bailey, Borwein, López de Prado & Zhu 2017).
- Question: does the procedure "pick the best in-sample trial" pick one that ranks below the median out of sample?
- Algorithm: M is the T×N matrix of per-period P&L of all N trials (synchronous rows). Split rows into S (even) contiguous blocks of T/S rows. For each of the `C(S, S/2)` combinations c: training set J = the S/2 chosen blocks in order, test set J̄ = the rest; R_c and R̄_c = the metric (e.g. Sharpe) of each trial on J and J̄; `n* = argmax R_c`; `ω̄_c = rank of R̄_{c,n*} among R̄_c / (N + 1)`; `λ_c = ln(ω̄_c / (1 − ω̄_c))`. `PBO = ∫_{−∞}^{0} f(λ) dλ ≈ #{λ_c ≤ 0} / C(S, S/2)`.
- Further outputs: performance degradation, the regression `R̄_{n*} = α + β·R_{n*} + ε` (β < 0 means higher IS performance predicts lower OOS); probability of loss `P[R̄_{n*} < 0]` (can be high even when PBO ≈ 0); first- and second-order stochastic dominance of the selected trial's OOS distribution over all trials'.
- Reading: the authors suggest S = 16 (`C(16, 8)` = 12,870 combinations; the paper prints 12,780), and propose, in the usual Neyman–Pearson spirit, rejecting a model whose estimated PBO exceeds 0.05. PBO = 0.5 means selection is no better than picking a trial at random; "PBO < 0.5" is therefore a weak bar, not the paper's threshold. N must be well above 10 for ω̄ to resolve; T should be twice the length used for selection.
- Limitations (theirs): every trial must be included (hidden trials bias PBO down); for guided searches use converged outcomes, not intermediate steps; it does not check that the backtest is correct; it cannot see a regime outside the sample; high PBO can occur among many equally skilful trials; never use CSCV to steer the search. Blocks of ~4 sessions (68 sessions, S = 16) break autocorrelation at block edges.
- Implementation: no maintained library found; implement directly (~50 lines). Cost: precompute per-block sums and sums of squares (S×N), then each combination is O(N); cheap enough for Rust at the end of every sweep.

**Parameter stability, plateaus and sensitivity heatmaps** (practice; Pardo 2008 discusses optimisation profiles; no canonical formula).
- Evaluate the metric over the whole grid; for the chosen θ*, report the neighbourhood (±1 grid step in each parameter): median metric of neighbours / metric at θ*, share of neighbours with positive P&L, and the worst neighbour. Prefer the centre of a broad plateau to an isolated peak. Show two-parameter heatmaps with the others fixed at θ*.
- Pitfalls: still in-sample; choosing by a smoothed surface is still a selection and counts toward N; grid spacing should follow the parameter's natural scale (logarithmic for lookbacks). Rust, end of sweep.

**Noise injection and stress** (practice; implement in the engine; Python on demand).
- Re-run with perturbed inputs: timing jitter (decide or fill δ = 1, 2, 5 s later: the data are 1 Hz), dropped seconds (simulated gaps), quote noise of a few ticks keeping bid ≤ ask and the chain consistent, and cost stress (slippage and charges × 1.5, × 2; needs a configured cost model, RULES rule 7). Output: the metric's distribution under each perturbation; a sign flip under small perturbations marks a fragile result. Record seeds.

## 5. Out-of-sample validation

**Hold-out.** One split, the test part touched once. It does not control for the number of trials, and every reuse turns it into in-sample data (Bailey et al. 2014; Harvey & Liu 2015, who also note the in-sample/out-of-sample power trade-off: a short in-sample period misses true discoveries). Record each access to the hold-out.

**Walk-forward analysis** (Pardo 2008).
- Windows: in-sample length L_is, out-of-sample length L_oos, step L_oos. Anchored: IS = [start, t); rolling: IS = [t − L_is, t). Optimise on IS, trade the next OOS window with the chosen parameters, concatenate the OOS windows into one walk-forward equity curve.
- Walk-forward efficiency: `WFE = annualised OOS return / annualised IS return`; ≥ 0.5 is commonly cited as acceptable and attributed to Pardo (unverified against the book).
- Pitfalls: one path only; L_is, L_oos, the step and the objective are hyper-parameters and trying several is more trials; WFE is unstable when IS return is small; trades open at a boundary are attributed to the window of their entry and excluded from the IS evaluation; regime breaks (below) dominate short samples.
- Implementation: date-boundary windows are simple index arithmetic (implement in Rust); index splitters exist: `sklearn.model_selection.TimeSeriesSplit(n_splits=5, *, max_train_size=None, test_size=None, gap=0)` (expanding; rolling with `max_train_size`; `gap` drops samples before each test set) and `skfolio.model_selection.WalkForward(test_size, train_size, freq=None, freq_offset=None, previous=False, expand_train=False, reduce_test=False, purged_size=0)`. The cost is N trials × windows engine runs: Python on demand.

**Purged k-fold with embargo** (López de Prado 2018, ch. 7).
- Each observation (trade or label) i has an interval [t_i,0, t_i,1]. Purging removes from training every i whose interval overlaps any test interval; embargo also removes training observations starting within h after a test block (the book suggests h ≈ 0.01·T; recalled, not re-read).
- Pitfall: k-fold trains on data after the test block, legitimate only when nothing in the strategy carries information backwards; the embargo must cover the longest feature lookback.

**Combinatorial Purged Cross-Validation (CPCV)** (López de Prado 2018, ch. 12).
- N contiguous groups, k of them test groups: `C(N, k)` splits and `φ = k·C(N, k)/N` complete OOS paths (N = 6, k = 2: 15 splits, 5 paths; N = 10, k = 2: 45 splits, 9 paths). Output: a distribution of path Sharpe ratios instead of one number.
- Implementation: `skfolio.model_selection.CombinatorialPurgedCV(n_folds=10, n_test_folds=8, purged_size=0, embargo_size=0)`, properties `n_splits`, `n_test_paths`; its purge is a fixed count of observations, not label end times, so it must be set to at least the longest holding period in observations. Python on demand.

**Avoiding leakage on this platform.** The unit is the trade with its [entry, exit] interval; positional trades span sessions and must be purged by interval. Group by session or expiry cycle so a trade stays in one group. Indicators may use past data inside an OOS window (that is not leakage), but statistics fitted on the whole sample (z-score means, volatility targets, "most liquid strike" chosen by end-of-day volume) are look-ahead (RULES rule 6). Contract-specification changes are natural split boundaries: per broker summaries of SEBI's 1 October 2024 circular, weekly index expiries were limited to one benchmark index per exchange from 20 November 2024 and contract sizes raised; NIFTY's weekly expiry moved to Tuesday from 1 September 2025 (circular text not read).

## 6. Resampling

**Bootstraps for dependent data.**
- IID (Efron): resample observations; destroys autocorrelation and volatility clustering, so it understates the variance of serially dependent P&L. Fine for per-trade outcomes only if trades are independent. `scipy.stats.bootstrap(data, statistic, n_resamples=9999, method='BCa'|'percentile'|'basic', rng=...)` is IID only.
- Moving-block (Künsch 1989): overlapping blocks of fixed length b; under-weights the ends. Circular-block (Politis & Romano 1992): blocks wrap around the end. Stationary (Politis & Romano 1994): block lengths geometric with mean b, so the resampled series is stationary and less sensitive to b.
- Classes: `arch.bootstrap.IIDBootstrap`, `MovingBlockBootstrap`, `CircularBlockBootstrap`, `StationaryBootstrap(block_size, *args, seed=None)` (`block_size` is the average length for the stationary bootstrap); `.conf_int(func, reps, method=...)` with `'basic'`, `'percentile'`, `'studentized'` (needs `std_err_func` or a slow nested bootstrap), `'norm'`, `'bc'`, `'bca'`.
- Block length (Politis & White 2004; Patton, Politis & White 2009): `b_opt = (2·Ĝ²/D̂)^{1/3}·n^{1/3}`, `Ĝ = Σ_{|k|≤M} λ(k/M)·|k|·γ̂(k)`, `ĝ(0) = Σ_{|k|≤M} λ(k/M)·γ̂(k)`, flat-top `λ(x) = min(1, 2(1 − |x|))`; `D_SB = 2·ĝ(0)²` (the 2009 correction) and `D_CB = (4/3)·ĝ(0)²`; asymptotic MSE ratio CB/SB `(2/3)^{2/3} ≈ 0.763`. `arch.bootstrap.optimal_block_length(x)` returns a DataFrame with columns `stationary` and `circular` (current source), caps b at `ceil(min(3√n, n/3))` and needs at least 11 observations.
- Pitfalls: with T ≈ 60 and b ≈ 3–5 there are only ~15 distinct blocks, so intervals are rough and under-cover; percentile intervals are biased for skewed statistics (prefer BCa or studentised). Python on demand; record method, block size, reps and seed.

**Monte Carlo on trade sequences.**
- Reshuffling (permutation without replacement): terminal P&L is fixed, the path changes: distributions of maximum drawdown, longest time under water, recovery time. It says nothing about the edge.
- Resampling with replacement: terminal P&L varies too: intervals for terminal P&L and drawdown. Both assume exchangeable, independent trades; concurrent or overlapping trades, volatility clustering and equity-dependent sizing break that; then aggregate to session P&L and block-bootstrap sessions.
- Risk of ruin: the share of B simulated paths whose equity touches a ruin level (capital × (1 − L)) within horizon H, reported with a Clopper–Pearson interval (0 ruins in B paths bounds the probability at about 3/B at 95%). It needs a configured capital base and sizing rule; neither has a default (RULES rule 7). Rust per run (B = 10,000 × trades is cheap), seeded.

**Confidence intervals for every headline metric.**

| Metric | Interval |
| --- | --- |
| mean session P&L | HAC t-interval (Rust per run) |
| Sharpe | Mertens/Opdyke or AR(1)-corrected asymptotic (Rust per run); stationary-bootstrap BCa or studentised (on demand) |
| win rate | Clopper–Pearson (`binomtest(...).proportion_ci(method='exact')`) |
| Sortino, Calmar, profit factor, expectancy per trade, expected shortfall | stationary bootstrap, BCa or percentile, with the count of tail observations shown |
| maximum drawdown, time under water | block-bootstrap or trade-sequence distribution, presented as a scenario distribution, not as a confidence interval for a parameter |

## 7. Pitfalls specific to this platform

- **Short history:** 55–68 sessions so far. Session-level tests have little power; MinTRL and "track record too short" belong next to every p-value.
- **Zero versus missing:** a session without a trade is a 0 in the P&L series; a session without data is a gap, excluded and counted.
- **Capital base:** the Sharpe of rupee P&L equals the Sharpe of returns only with a constant capital base; return on margin depends on a margin model the archive does not hold; the risk-free rate and periods per year are configured inputs, not defaults.
- **Intraday granularity:** per-minute P&L raises T but brings intraday seasonality and strong dependence; session P&L is the conventional unit, and anything finer needs HAC or block methods.
- **Many users, one dataset:** every user's trials on the same strategy family and data are part of the same search; the trial count is per family and dataset, not per sweep.

## Must be recorded by the platform

Without these, DSR, PBO, the haircut, SPA and the walk-forward results cannot be computed honestly:

1. **Every trial**, not just sweeps: strategy family, code hash and engine version, the full parameter vector, start and end, and who ran it and when; trials abandoned or re-run included. This is N.
2. **Each trial's per-session P&L series** on a common session calendar (gaps marked, not filled), plus its trade list with entry and exit timestamps, legs, quantities, fills and costs. This is the CSCV matrix, V[{SR̂_n}], N̂, and the SPA/StepM/MCS input.
3. **Which trial was selected, by what objective, and when**; and every access to a hold-out period.
4. **Split boundaries:** hold-out, walk-forward windows (anchored or rolling, L_is, L_oos, step), CV groups, purge and embargo sizes, CSCV's S.
5. **Every random procedure's seed, generator and settings:** bootstrap method, block size (and how chosen), reps; permutation and random-entry B; noise-injection magnitudes.
6. **Inputs to annualisation and excess return:** periods per year used, risk-free rate (or "none"), capital base and sizing rule; each labelled `-unverified` where unverified.
7. **Data and cost provenance:** archive files and hashes per session, replay-store version, cost-model version and parameters, so any trial can be reproduced and a rerun recognised as the same trial.

## Sources

- Aronson, D. R. (2006). *Evidence-Based Technical Analysis*. Wiley. (Monte Carlo permutation and data-mining bias; not re-read.)
- Bailey, D. H., & López de Prado, M. (2012). The Sharpe Ratio Efficient Frontier. *Journal of Risk* 15(2) (pages unverified). [SSRN 1821643](https://ssrn.com/abstract=1821643); [PDF](https://www.davidhbailey.com/dhbpapers/sharpe-frontier.pdf) (read: eqs. 4, 8, 11, 13).
- Bailey, D. H., & López de Prado, M. (2014). The Deflated Sharpe Ratio. *Journal of Portfolio Management* 40(5), 94–107. [SSRN 2460551](https://papers.ssrn.com/abstract=2460551); [PDF](https://www.davidhbailey.com/dhbpapers/deflated-sharpe.pdf) (read: eqs. 1–2, example, A.3).
- Bailey, D. H., Borwein, J. M., López de Prado, M., & Zhu, Q. J. (2014). Pseudo-Mathematics and Financial Charlatanism. *Notices of the AMS* 61(5), 458–471. [PDF](https://carmamaths.org/jon/backtest.pdf) (read: Prop. 2.1, Theorem 3.1).
- Bailey, D. H., Borwein, J. M., López de Prado, M., & Zhu, Q. J. (2017). The Probability of Backtest Overfitting. *Journal of Computational Finance* 20(4) (pages 39–69 unverified), doi:10.21314/JCF.2016.322. [SSRN 2326253](https://papers.ssrn.com/abstract=2326253); [PDF, Feb 2015 version](https://www.davidhbailey.com/dhbpapers/backtest-prob.pdf) (read: Alg. 2.3, §§3–5).
- Benjamini, Y., & Hochberg, Y. (1995). Controlling the False Discovery Rate. *JRSS B* 57(1), 289–300. Benjamini, Y., & Yekutieli, D. (2001). The control of the false discovery rate in multiple testing under dependency. *Annals of Statistics* 29(4), 1165–1188. Holm, S. (1979). A simple sequentially rejective multiple test procedure. *Scandinavian Journal of Statistics* 6(2), 65–70. (Formulas as restated in Harvey & Liu 2015; journal details from memory.)
- Christie, S. (2005). Is the Sharpe ratio useful in asset allocation? MAFC Research Paper 31, Macquarie University (cited via Bailey & López de Prado 2012; unverified).
- Hansen, P. R. (2005). A Test for Superior Predictive Ability. *Journal of Business & Economic Statistics* 23(4), 365–380.
- Hansen, P. R., Lunde, A., & Nason, J. M. (2011). The Model Confidence Set. *Econometrica* 79(2), 453–497.
- Harvey, C. R., & Liu, Y. (2015). Backtesting. *Journal of Portfolio Management*, Fall 2015, 42(1), 13–28 (volume as indexed). [PDF](https://people.duke.edu/~charvey/Research/Published_Papers/P120_Backtesting.PDF) (read).
- Harvey, C. R., Liu, Y., & Zhu, H. (2016). …and the Cross-Section of Expected Returns. *Review of Financial Studies* 29(1), 5–68. [SSRN 2513152](https://papers.ssrn.com/abstract=2513152).
- Harvey, C. R., & Liu, Y. (2020). False (and Missed) Discoveries in Financial Economics. *Journal of Finance* 75(5), 2503–2553, doi:10.1111/jofi.12951. [arXiv 2006.04269](https://arxiv.org/abs/2006.04269).
- Künsch, H. R. (1989). The jackknife and the bootstrap for general stationary observations. *Annals of Statistics* 17(3), 1217–1241 (from memory).
- Ledoit, O., & Wolf, M. (2008). Robust performance hypothesis testing with the Sharpe ratio. *Journal of Empirical Finance* 15(5), 850–859. [PDF](https://uzh.ch/cmsssl/econ/dam/jcr:ffffffff-935a-b0d6-0000-00007214c2bc/jef_2008pdf.pdf) (read: §3, Alg. 3.1).
- Lo, A. W. (2002). The Statistics of Sharpe Ratios. *Financial Analysts Journal* 58(4), 36–52. [PDF](https://traders.studentorg.berkeley.edu/papers/The-Statistics-of-Sharpe-Ratios.pdf) (read: eqs. 8–10, 14–15, 20, Table 2).
- López de Prado, M. (2018). *Advances in Financial Machine Learning*. Wiley. Ch. 7 (purging, embargo), ch. 12 (CPCV), ch. 14 (backtest statistics); not re-read, formulas cross-checked against skfolio's source.
- López de Prado, M., & Lewis, M. J. (2019). Detection of false investment strategies using unsupervised learning methods. *Quantitative Finance* 19(9) (pages unverified). [SSRN 3167017](https://ssrn.com/abstract=3167017) (read: §§4–8).
- López de Prado, M., & Bailey, D. H. (2021). The False Strategy Theorem: A Financial Application of Experimental Mathematics. *American Mathematical Monthly* 128(9), 825–831, doi:10.1080/00029890.2021.1965068 (statement read via López de Prado & Lewis 2019).
- López de Prado, M., Lipton, A., & Zoonekynd, V. (2025). How to Use the Sharpe Ratio. [SSRN 5520741](https://papers.ssrn.com/abstract=5520741) (not readable: 403); [replication code](https://github.com/zoonek/2025-sharpe-ratio) (`functions.py` read: `sharpe_ratio_variance`, `probabilistic_sharpe_ratio`, `minimum_track_record_length`).
- Masters, T. (2018). *Testing and Tuning Market Trading Systems: Algorithms in C++*. Apress. Ch. 7, Permutation Tests.
- Mertens, E. (2002). Comments on variance of the IID estimator in Lo (2002). Working paper, University of Basel (cited via Bailey & López de Prado 2012; unverified).
- Newey, W. K., & West, K. D. (1987). A simple, positive semi-definite, heteroskedasticity and autocorrelation consistent covariance matrix. *Econometrica* 55(3), 703–708. Newey & West (1994). Automatic Lag Selection in Covariance Matrix Estimation. *Review of Economic Studies* 61(4), 631–653.
- O'Connor, M. C. (2024). Revisiting Hypothesis Testing with the Sharpe Ratio. *Econ Journal Watch* 21(1), 113–155. [Article](https://econjwatch.org/articles/revisiting-hypothesis-testing-with-the-sharpe-ratio).
- Opdyke, J. D. (2007). Comparing Sharpe ratios: So where are the p-values? *Journal of Asset Management* 8(5), 308–336. [RePEc](https://ideas.repec.org/a/pal/assmgt/v8y2007i5d10.1057_palgrave.jam.2250084.html).
- Paleologo, G. A. *The Elements of Quantitative Investing*. Wiley (2024/2025; ch. 8, Rademacher Anti-Serum; not read).
- Pardo, R. (2008). *The Evaluation and Optimization of Trading Strategies*, 2nd ed. Wiley (walk-forward analysis and efficiency; not read).
- Patton, A., Politis, D. N., & White, H. (2009). Correction to "Automatic Block-Length Selection for the Dependent Bootstrap". *Econometric Reviews* 28(4), 372–375. [PDF](https://public.econ.duke.edu/~ap172/Patton_Politis_White_2009.pdf) (read).
- Politis, D. N., & Romano, J. P. (1992). A circular block-resampling procedure for stationary data. In *Exploring the Limits of Bootstrap*, Wiley, 263–270 (from memory). Politis & Romano (1994). The Stationary Bootstrap. *JASA* 89(428), 1303–1313.
- Politis, D. N., & White, H. (2004). Automatic Block-Length Selection for the Dependent Bootstrap. *Econometric Reviews* 23(1), 53–70, doi:10.1081/ETC-120028836.
- Romano, J. P., & Wolf, M. (2005). Stepwise Multiple Testing as Formalized Data Snooping. *Econometrica* 73(4), 1237–1282.
- White, H. (2000). A Reality Check for Data Snooping. *Econometrica* 68(5), 1097–1126.
- SEBI index-derivatives measures (circular of 1 October 2024), as summarised by [Zerodha](https://zerodha.com/z-connect/business-updates/sebis-new-rules-for-index-derivatives-heres-whats-changing) and [Zerodha support](https://support.zerodha.com/category/trading-and-markets/trading-faqs/f-otrading/articles/weekly-expiries-discontinued-for-certain-index-derivatives); circular not read.
- Library documentation (read 2026-10-29): [arch bootstrap](https://arch.readthedocs.io/en/latest/bootstrap/bootstrap.html), [arch SPA](https://arch.readthedocs.io/en/latest/multiple-comparison/generated/arch.bootstrap.SPA.html), [StepM](https://arch.readthedocs.io/en/latest/multiple-comparison/generated/arch.bootstrap.StepM.html), [MCS](https://arch.readthedocs.io/en/latest/multiple-comparison/generated/arch.bootstrap.MCS.html), [optimal_block_length](https://arch.readthedocs.io/en/latest/bootstrap/generated/arch.bootstrap.optimal_block_length.html) and its [source](https://github.com/bashtage/arch/blob/main/arch/bootstrap/base.py); [statsmodels multipletests](https://www.statsmodels.org/stable/generated/statsmodels.stats.multitest.multipletests.html), [HAC options](https://www.statsmodels.org/stable/generated/statsmodels.regression.linear_model.RegressionResults.get_robustcov_results.html), [sign_test](https://www.statsmodels.org/stable/generated/statsmodels.stats.descriptivestats.sign_test.html); SciPy [wilcoxon](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.wilcoxon.html), [binomtest](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.binomtest.html), [permutation_test](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.permutation_test.html), [bootstrap](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.bootstrap.html), [false_discovery_control](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.false_discovery_control.html), [kurtosis](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.kurtosis.html); [scikit-learn TimeSeriesSplit](https://scikit-learn.org/stable/modules/generated/sklearn.model_selection.TimeSeriesSplit.html); skfolio [CombinatorialPurgedCV](https://skfolio.org/generated/skfolio.model_selection.CombinatorialPurgedCV.html) and [source](https://github.com/skfolio/skfolio/blob/main/src/skfolio/model_selection/_combinatorial.py), [WalkForward](https://skfolio.org/generated/skfolio.model_selection.WalkForward.html); [statrs distributions](https://docs.rs/statrs/latest/statrs/distribution/index.html).

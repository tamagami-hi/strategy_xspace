# What-if simulator for index options: the models

Research report, 2026-12-25. It covers the models only; how firms, exchanges and vendors run such tools is the other report.

**How to read the evidence.** Each claim that matters ends with one of these:

- **[shown]**: the linked source shows it.
- **[measured here]**: my own quick calculation for this report, on Yahoo's public daily data for NIFTY, India VIX, the S&P 500 and VIX, 2008 to 24 December 2026. Nobody has reviewed these, they are daily closes only, and your own archive should replace them. The method is in the appendix.
- **[inferred]**: my reasoning, not a source.
- **[not verified]**: I could not confirm it.

---

## The answer in one page

**First version: paths from history, prices from today's own chain, moved by a measured rule.**

1. **Paths: filtered historical simulation.** Take real past moves of the index in short blocks, divide each by the volatility expected at that time, shuffle, and multiply by the volatility expected now. Run it on a "variance clock", so that the open, lunch, close and the overnight gap each get their true share. Overnight gaps come from their own pool.
2. **Prices: the live chain, not a model.** Turn the quotes into implied volatilities, interpolate between quoted strikes, and use an SVI curve only beyond the last good quote.
3. **Moving the surface:** keep the smile's shape around the new index level, then shift its height by `R × skew × index move`, plus a random part drawn from the same past block as the move. R is the *skew-stickiness ratio*. At 30 days it is about 1.4 for both the S&P 500 and NIFTY. **I found nobody who has published it for options with under a week left, so it must be measured on your own chains first.**
4. **Extremes shown apart.** Falls of 3%, 5% and 8%, a gap, and replays of days such as 4 June 2024 are stress cases with no probability attached.
5. **Two probabilities, never one:** what history gives and what option prices give.

**Second version.** Let height, skew and curvature each have their own dynamics, tied to the index (the approach of [François et al.](https://memento.epfl.ch/public/upload/files/Franoispaper.pdf), which has been backtested on straddles). Make volatility remember the path. Remove arbitrageable surfaces by reweighting. Blend the historical and option-implied probabilities. Add one self-contained model with jumps as a challenger.

**Why.** At horizons of a day, forecasts from past returns beat those from option prices ([Shackleton et al. 2010](https://eprints.lancs.ac.uk/id/eprint/45542/1/10.pdf)). Filtered history was the most statistically consistent of 15 methods in [a comparison on Spain's IBEX 35](https://www.cnmv.es/DocPortal/Publicaciones/MONOGRAFIAS/DT67en.pdf) (one month ahead), which rejected Heston and the lognormal; in my own check on NIFTY it was the only one of six not rejected. And even a 17-parameter model misses S&P 500 options of up to a week by 1.9 volatility points on average ([Bandi et al. 2026](https://arxiv.org/pdf/2603.29430)), whereas a fitted chain starts from the market's own prices.

**The strongest argument against this choice.** Paths and prices come from two separate sources that nothing forces to agree. If history is calmer than the options assume, almost *every* option-selling strategy will show an average profit. That profit is an assumption we put in, not a discovery. A single arbitrage-free model cannot make this mistake: in it, every strategy earns nothing on average before costs, interest apart. So the tool may rank risks and show where losses lie, but its **average P&L must never be presented as an edge**.

---

## Terms used

| Term | Meaning |
|---|---|
| Forward, F | The index level the options themselves imply for the expiry |
| Implied volatility (IV) | The volatility that makes the Black formula return the market price |
| Log-moneyness, k | `ln(strike / F)`: 0 at the money, negative for lower strikes |
| Total variance, w | `IV² × time to expiry`: the variance the option still has to live through |
| Smile, skew | IV plotted against k; the skew is its slope at the money (negative for an index) |
| Volatility point | One percentage point of IV: from 12% to 13% |
| Surface | The smiles of all expiries together |
| Real-world probability, P | How often things happen |
| Risk-neutral probability, Q | The probabilities that make today's option prices fair bets; they include the price of fear |

---

## 1. Generating the index's paths

### 1.1 What a generator has to reproduce

| Fact about NIFTY | Number | Status |
|---|---|---|
| Share of daily variance that arrives overnight | 39% (2021–2026); S&P 500 29% (2018–2026) | [measured here] |
| Volatility per hour at 09:15–10:00, 11:00–12:00, 14:00–15:00 | 0.35%, 0.22%, 0.33% (futures, 2011–2018) | [shown] [Singh & Gangwar 2018](https://mpra.ub.uni-muenchen.de/89689/1/MPRA_paper_89689.pdf) |
| Falls of 4% or more in a day, 2018–2026 | 10; a normal curve with the same spread expects 0.2 | [measured here] |
| Excess kurtosis of daily returns (0 for a normal) | 20.9 raw; **1.9 after dividing each day by the previous India VIX** | [measured here] |

The last row matters most. Most of the "fat tail" in NIFTY's daily returns is not freak days in calm markets. It is *volatility itself changing*. A method that knows today's volatility removes most of the problem before any exotic model is needed. What remains is real, and skewed to the downside. [inferred from the measurement]

**The variance clock, with numbers.** Take Monday 09:45 with a Tuesday 15:30 expiry. Using the 39% overnight share and the hourly pattern above:

| | By calendar hours | By variance |
|---|---|---|
| Used up between 09:45 and Monday's close | 19% | 35% |
| Fall in the at-the-money straddle if nothing moves | −10% | −19% |

A simulator that ages options by calendar time makes intraday decay look half as fast as it should on that day. The option market sets its own clock, which can be read from the ATM total variance at different times of day; [Todorov and Zhang](https://www.kellogg.northwestern.edu/faculty/todorov/htm/papers/odp.pdf) do this with zero- and one-day S&P 500 options and find that the pattern changes from year to year [shown]. Cboe's one-day VIX also [counts business minutes, not calendar time](https://cdn.cboe.com/resources/indices/governance/Volatility_Index_Methodology_Cboe_1-Day_Volatility_Index.pdf) [shown].

**India's settlement rule changes the last half hour.** Since 7 December 2026, expiring index contracts settle on the index computed from its constituents' volume-weighted average prices over the last 30 minutes of continuous trading, and stop trading at 15:30 ([SEBI circular, 15 October 2026](https://www.sebi.gov.in/sebi_data/attachdocs/oct-2026/1792079571420.pdf)) [shown]. From August 2026 until then, the closing auction price decided it [shown, same circular; the 3 August start is from press reports]. Before that, the close was itself [an average of the last 30 minutes](https://www.goodreturns.in/classroom/2013/09/how-is-the-cnx-nifty-closing-price-calculated-207553.html) (secondary source).

An average moves less than its last point. If a fraction *f* of the averaging window is left, the remaining variance is `f³/3` of the window's variance instead of `f`. So an at-the-money option at 15:00 is worth about **58%** of what Black's formula with spot settlement says, and with 10 minutes left about 19%, when the average so far sits at the strike. [inferred; treats the volume-weighted average as a time average] The simulator needs this payoff, by date.

### 1.2 Geometric Brownian motion (GBM)

**Idea.** Each step is an independent draw from a bell curve with constant volatility: `dS/S = μ dt + σ dW`. One parameter matters, σ.

**Right:** simple, fast, and adequate for the middle of the distribution over a day or so if σ is current. **Wrong:** no volatility clustering, no gaps, no skew, no link between a fall and rising volatility; so its implied smile is flat, which you have ruled out. In my check it broke its own 1% loss line 2.6 times too often at one day and 3.4 times at five days (table in 1.10). Keep it only as the yardstick others must beat.

### 1.3 Plain and block bootstrap

**Idea.** Do not assume a curve; replay past returns in random order. The block version draws runs of consecutive returns so that clustering inside a block survives. The [stationary bootstrap](https://gnosis.library.ucy.ac.cy/handle/7/57533) of Politis and Romano (1994) uses blocks of random length [shown, abstract only].

**Right:** real tails, real skew, real gaps, no parameters except block length. **Wrong:** it ignores what kind of day today is. It mixes March 2020 with a sleepy August, so ranges are too wide on calm days and too narrow on wild ones. It also cannot produce anything worse than the worst move in its window; the Bank of England paper [makes this point about historical simulation](https://www.bankofengland.co.uk/-/media/boe/files/working-paper/2015/filtered-historical-simulation-value-at-risk-models-and-their-competitors.pdf) [shown]. For intraday use, a 09:20 block must never be pasted at 12:30 without rescaling.

### 1.4 Filtered historical simulation (FHS): recommended

**Idea.** Replay past *surprises*, not past returns.

1. For each past interval, compute `z = return / volatility expected then`.
2. Draw blocks of z.
3. Multiply by the volatility expected now for that slot of the day.

*Example.* One day the index fell 0.60% between 10:00 and 10:30 when 0.30% was the expected size: z = −2. Today the same slot expects 0.20%, so the path takes −0.40%.

The filter is usually GJR-GARCH: `h(t+1) = ω + (α + γ·[r<0]) r² + β h(t)`, four parameters fitted in seconds, where γ lets falls raise volatility more than rises. For intraday data, [Engle and Sokalska (2012)](https://ideas.repec.org/a/oup/jfinec/v10yi1p54-83.html) multiply three parts, daily × time of day × a short-lived intraday part [shown, abstract only], which fits your data well.

**Evidence.**
- In 21 years of monthly forecasts of Spain's IBEX 35, GJR-GARCH with filtered history gave [the most statistically consistent densities](https://www.cnmv.es/DocPortal/Publicaciones/MONOGRAFIAS/DT67en.pdf) of 15 schemes; the lognormal, Heston and the raw option-implied density were rejected (Crisóstomo & Couso 2017) [shown]. The same method with only six months of history failed: **the length of history matters as much as the method.**
- Scaling by volatility [changes correlations and autocorrelation](https://www.bankofengland.co.uk/-/media/boe/files/working-paper/2015/filtered-historical-simulation-value-at-risk-models-and-their-competitors.pdf) and rests on the scaled surprises being stable through time (Gurrola-Perez & Murphy 2015) [shown].
- On books of options, a neural model did better: average coverage at the 99% level was 98.9% against [97.4% for FHS](https://arxiv.org/pdf/2202.07148) (Cohen, Reisinger & Wang 2022) [shown]. So FHS understated option-book tails there.

**Failure modes for 0 to 5 days left:** a scheduled event (Budget, RBI, election) that the filter cannot foresee but the options already price; too few extreme blocks; a fall early in the path must raise volatility later in the same path, or multi-hour losses come out too small.

### 1.5 Jumps: Merton and Kou

**Idea.** Ordinary wiggling plus sudden jumps at random times. Merton: jump sizes are normal (4 parameters: σ, jump rate, mean, spread). [Kou (2002)](https://www.ipam.ucla.edu/abstract/?tid=4269): sizes follow two exponential curves, one up and one down (5 plus drift).

**Right:** jumps are what gives very short options a steep smile. Weekly S&P 500 options carry [a changing negative jump tail that volatility alone does not explain](https://www.nber.org/papers/w21491) (Andersen, Fusari & Todorov) [shown, abstract]. **Wrong:** no volatility clustering, so the smile flattens too fast as expiry lengthens [inferred]; and jump rate and jump size trade off, so different pairs fit the same chain. [inferred; I did not verify the calibration literature] Costs milliseconds to seconds to fit one expiry.

### 1.6 Heston and Bates

**Idea.** Volatility is itself random, pulled back to a mean, and correlated with the index: `dv = κ(θ − v)dt + ξ√v dW₂`, correlation ρ < 0. Heston has 5 parameters; Bates adds Merton jumps, 8.

**Right:** clustering, falling index with rising volatility, and quick semi-closed prices. **Wrong at your horizons:** see 3.4. Briefly, over a day volatility has little time to move, so Heston's distribution is nearly normal. As a *forecaster*, Heston was rejected in the comparison above for putting too much weight on the left tail [shown].

### 1.7 SABR, local volatility, local-stochastic volatility

- **SABR** (3 free parameters per expiry): made for one smile at a time. Its hedging dynamics are good; see 4.3. It is not a multi-day path model: volatility has no mean reversion.
- **Local volatility:** volatility is a fixed function of level and time, fitted to match every price today. Perfect today, wrong tomorrow: Hagan et al. (2002) show its smile [moves the opposite way to the market's](https://iphone.next-finance.net/IMG/pdf/pdf_SABR.pdf) [shown]. Dumas, Fleming and Whaley found it [no better than smoothing Black-Scholes volatilities](https://www.nber.org/papers/w5500) out of sample [shown, abstract].
- **Local-stochastic (LSV):** a stochastic model corrected to match today's surface, usually calibrated with the [particle method](https://www.risk.net/derivatives/2135540/being-particular-about-calibration). It is built for exotic options, is heavy, and still leaves the dynamics to a mixing choice you must make. Too much machinery for this purpose. [inferred]

### 1.8 Rough volatility

**Idea.** Volatility's own path is far more jagged than Brownian motion (Hurst exponent H near 0.1 instead of 0.5), which makes short skews steep without jumps. 3 or 4 parameters plus a curve.

**The sources disagree.**
- Against: between one week and three months, rough models [did worse than one-factor ordinary models](https://arxiv.org/pdf/2401.03345) with as many parameters (Abi Jaber & Li 2025). For options under a week, rough Heston missed by [2.8 volatility points](https://arxiv.org/pdf/2603.29430) even with its term structure corrected [both shown].
- For: Alfeus and Mokone report that *nonlinear* rough models [improve 0DTE fits](https://papers.ssrn.com/sol3/Delivery.cfm/6802138.pdf?abstractid=6802138&mirid=1) [search extract only; the file did not open].

Slow to simulate and to fit. Not for a first or second version.

### 1.9 Regime switching and machine-learned generators

**Regime switching:** the market hops between, say, calm and wild states, each with its own volatility and a chance of moving to the other. A useful description over weeks. Over minutes to days the chain already says which state we are in, so it adds little. [inferred]

**Machine-learned (GANs, diffusion):** a network learns to produce paths that look like the past.
- A Wells Fargo comparison found the best performers were [plain historical simulation, GARCH and one GAN](https://arxiv.org/pdf/2401.10370); its data were yield curves [shown].
- [VolGAN](https://ora.ox.ac.uk/objects/uuid:001da2f7-8b4d-45b4-bb1c-cf456af000e3) (Vuletić & Cont 2024) generates index and surface together [shown, abstract].
- A 2026 latent-diffusion model of S&P 500 surfaces looks realistic, but [its ranges are too narrow](https://arxiv.org/pdf/2608.22478), and simply keeping yesterday's surface still wins at one day [shown].

A generator whose ranges are too narrow is the wrong failure for a risk tool. Your per-second chains began in September 2026: some 80 trading days. Seconds are many, but independent *days* are what teach tails. Not yet. [inferred]

### 1.10 A check on NIFTY itself

Each method forecast NIFTY's next 1 and 5 days from 2018 to 2026, using only earlier data, with no drift. A perfect method has 90% of outcomes inside its 90% range and 1% below its 1% line. CRPS is the average forecast error of the whole distribution; lower is better. KS p below 0.05 means the forecast is detectably wrong. [measured here]

| Method | 1 day: in 90% | below 1% | CRPS | KS p | 5 days: in 90% | below 1% | CRPS | KS p |
|---|---|---|---|---|---|---|---|---|
| GBM, 60-day volatility | 89.2 | 2.64 | 0.532 | 0.000 | 86.3 | 3.42 | 1.252 | 0.006 |
| Lognormal at India VIX | 94.2 | 1.05 | 0.523 | 0.000 | 92.0 | 1.14 | 1.231 | 0.033 |
| Same, VIX scaled to past reality | 90.1 | 1.82 | 0.518 | 0.000 | 86.3 | 2.28 | 1.228 | 0.002 |
| Past surprises scaled by VIX | 89.4 | 1.32 | 0.518 | 0.003 | 86.6 | 1.59 | 1.223 | 0.004 |
| **GJR-GARCH filtered history** | 91.7 | 1.05 | 0.517 | 0.058 | 88.2 | 1.14 | 1.228 | 0.131 |
| Plain history | 92.8 | 0.77 | 0.534 | 0.003 | 92.5 | 0.68 | 1.242 | 0.018 |

- Filtered history is the only method not rejected at either horizon.
- The differences in CRPS are small. The gain over good simple methods is in the tails and in honesty, not in magic foresight.
- "Lognormal at India VIX" is right at the 1% line but too wide in the middle: its 50% range caught 59%. That is the premium in option prices, seen directly.
- 439 five-day periods contain about 4 expected breaches of a 1% line, so that column separates only the bad from the good.

---

## 2. Real-world against risk-neutral probabilities

**Idea.** A home insurer charges more than the average claim. If you read fire probabilities from premiums, you would think fires are commoner than they are. Option prices are premiums.

Formally, the option chain gives the risk-neutral density `q(K) = e^{rT} ∂²C/∂K²`. The real-world density is `p(x) = q(x) / m(x)` up to scaling, where *m* is the price the market puts on money in state *x*. Options give only *q*. Without further assumptions, **m and p cannot be separated**: Borovička, Hansen and Scheinkman (2016) show that [recovering p from prices alone gives the wrong measure in general](https://arxiv.org/abs/1412.0042) [shown, abstract].

| Method | Probabilities it gives |
|---|---|
| GBM, bootstrap, FHS, regime or ML models fitted to past returns | Real-world, assuming the past resembles the future |
| Heston, Bates, Kou, SABR, local, LSV, rough fitted to the **chain** | Risk-neutral |
| The same models fitted to **past returns** | Real-world, but they then no longer match the chain |

**How big is the gap for NIFTY?** It depends on which "implied" number is used, and the sources do not agree.

- India VIX was above the following month's realised volatility on 78% of days since 2021; the median ratio of realised to VIX was 0.80 [measured here].
- But India VIX itself sits above at-the-money IV, by a median 1.4 points, and at-the-money implied variance was [0.96 to 1.06 times realised](https://github.com/Dhirajdas18/implied-vol-surface), so roughly fair (an unreviewed personal project on NSE closing prices, 2015–2026) [shown].
- In the same project, monthly NIFTY falls over 5% were priced at 11.4% and happened 12.0% of the time (142 months) [shown]. No large crash premium is visible, though 142 months is a small sample.
- Short NIFTY options earned [overnight and lost intraday](https://econpapers.repec.org/RePEc:wly:jfutmk:v:44:y:2024:i:8:p:1320-1337) over 2017–2020: the premium was a reward for overnight risk (Bhat, Pandey & Rao 2024) [shown, abstract].
- For S&P 500 0DTE options, the annualised variance premium was [up to four times that of longer options](https://fmai.memberclicks.net/assets/docs/Derivatives2025/Almeida.pdf), mainly for *upside* moves (Almeida, Freire & Hizmeri 2025) [shown]. Yet Chong and Todorov find 0DTE prices [correctly reflect the index's current volatility](https://economics.smu.edu.sg/sites/economics.smu.edu.sg/files/economics/pdf/Seminar/2024/20241212.pdf) [shown].

**So do not hard-code a discount such as "real volatility is 0.85 of implied".** Measure it by days to expiry and by day against night.

**What it does to a number on the screen.** Index 25,447, 12% IV, Monday 09:45 to Tuesday's close [worked here, plain lognormal]:

| | Options' view (12%) | 0.85 × that volatility |
|---|---|---|
| Ends below 25,127 | 3.5% | 1.7% |
| **Touches** 25,127 at some time before | about 7% | about 3.4% |

Two lessons. A modest change of measure halves the probability. And "reaches a level" is about **twice** as likely as "ends beyond it" (reflection principle), which matters for anyone with a stop-loss. The screen must say which it shows. Also, any single path has probability zero; only *sets* of paths have a chance.

**How practitioners cross from Q to P.**
1. *Tilt by risk aversion.* Multiply q by a power of the index level. Bliss and Panigirtzoglou (2004) found [the adjusted densities forecast well and the raw ones did not](https://econpapers.repec.org/RePEc:fip:fedhwp:wp-01-15) [shown, abstract].
2. *Recalibrate on the record.* For each past day, note where the outcome fell in that day's option-implied distribution, `u = Q(outcome)`. If the u values are not evenly spread, their own distribution function C corrects the forecast: `P(x) = C(Q(x))`. Shackleton, Taylor and Yu found this kind of correction [gave the best test results](https://eprints.lancs.ac.uk/id/eprint/45542/1/10.pdf) [shown].
3. *Blend.* In that study, history won at one day, the two were level at one week, options won at two and four weeks, and **a mix of both was best at one day and one week** [shown].

Method 3 is my choice for version two, because your horizons are exactly where the mix won.

**Drift.** At 12% a year, drift is about 0.05% a day against a typical daily move of 0.9%. Set it to zero and say so; over these horizons the P/Q question is about width and shape, not direction. [inferred]

**Which is used where.** *Paths* use P, because the question is how often something happens. *Prices along the path* use the moved market surface, because that is what someone would quote you there.

---

## 3. The surface at the chosen moment

### 3.1 Steps

1. **Forward.** For each expiry, from put-call parity at the few strikes nearest the money: `F = K + e^{rT}(C − P)`; take the median. On NIFTY this agreed with futures within [a median 2 hundredths of a percent](https://github.com/Dhirajdas18/implied-vol-surface) [shown].
2. **Clean.** Use only out-of-the-money options. Keep both bid and ask as volatilities. Drop crossed, stale and one-sided quotes as *points*, but keep an ask with no bid as an upper limit.
3. **Fit** each expiry on its own.
4. **Check** for arbitrage, and repair only where the breach exceeds the spread.
5. **Keep what the fit missed** at each strike, let it fade during the path, and report the fit's error on screen.

### 3.2 The choices

**SVI** (5 numbers per expiry): `w(k) = a + b( ρ(k−m) + √((k−m)² + s²) )`. A tilted hyperbola: straight wings, round bottom. Its wings respect the limit no smile may exceed: total variance grows at most like 2|k|. No butterfly arbitrage requires, for all k,

`g(k) = (1 − k w′/2w)² − (w′²/4)(1/w + 1/4) + w″/2 ≥ 0`,

which says the implied probability density is never negative. No calendar arbitrage requires that w never falls as expiry lengthens. ([Gatheral & Jacquier 2014](https://arxiv.org/pdf/1204.0646)) [shown]

**SSVI** ties all expiries together with 3 numbers per expiry and simple no-arbitrage conditions; [Corbetta et al. (2019)](https://arxiv.org/pdf/1804.04924) give a fast robust fit. In their example the fit is inside the spread *except* for the three or four shortest maturities on the left wing [shown]. That is your region.

**SABR** has 3 numbers and is easy, but its wings are less controllable. **Splines** fit anything between quotes and say nothing sensible beyond them.

**What the NIFTY evidence says.** From 17,362 fitted smiles, holding quotes out and predicting them ([same project](https://github.com/Dhirajdas18/implied-vol-surface), closing prices, unreviewed) [shown]:

| Median error, volatility points | SVI | Straight lines | Quadratic |
|---|---|---|---|
| Between quoted strikes | 0.35 | **0.26** | 0.70 |
| Beyond the last quotes | **0.97** | 1.75 (held flat) | 2.02; 5.85 on weeklies |

So interpolate the market inside, and use SVI outside. **SVI showed butterfly arbitrage in 34% of expiries with seven days or less**, against 1% beyond 120 days; a penalty in the fit cured 97% of the weekly ones at little cost [shown]. The check is therefore compulsory, not optional.

### 3.3 Quotes, wings and very short expiries

- Weight each strike by how much its price reveals about volatility: vega ÷ spread. Better still, charge no error while the curve is inside bid and ask. [inferred, standard practice]
- Far wings trade at a few ticks, where one tick is several volatility points. Fit those in **price**, not volatility. [inferred]
- Work in scaled distance `z = k / √(ATM total variance)`. A strike 1.5% away is far with a day left and near with a month left; z puts them on one ruler.
- Fit each weekly expiry separately. ATM volatility under a week [oscillates from expiry to expiry](https://arxiv.org/pdf/2603.29430) rather than forming a smooth curve (S&P 500) [shown], and events make it worse.
- In the last hour, stop quoting IV. It explodes on small price errors. Work with the straddle's price and the settlement rule of 1.1. [inferred]

### 3.4 Why Heston alone usually misses the short skew

1. **Not enough time.** In Heston the index moves continuously and volatility drifts, so over a very short time the return is almost a normal draw with today's volatility. The skew it can show has a finite limit as expiry nears, while the market's is much steeper. Fitting it often needs [an unrealistically high volatility of volatility](https://arxiv.org/pdf/1906.06930) [shown].
2. **Too stiff.** One-factor Heston's forward variance [can only rise or only fall with expiry](https://arxiv.org/pdf/2603.29430) [shown], so it cannot follow two weeklies with an event between them.

Numbers for the S&P 500, May 2022 to May 2023 ([Bandi et al. 2026](https://arxiv.org/pdf/2603.29430)) [shown]:

| Model | Parameters | Same-day options: error, share inside bid/ask | Up to a week: error, share inside |
|---|---|---|---|
| Two-factor Heston + jumps | 17 | 0.47 points, 78% | 1.88 points, 30% |
| Rough Heston, shifted for the second test | 4; 9 | 1.68, 32% | 2.77, 10% |
| Their expansion model | 8; 13 | 0.43, 82% | 1.02, 38% |

Jumps repair a single expiry. Nothing repairs a week of expiries together well. (Figueroa-López and Ólafsson cite S&P 500 work finding that [simple jumps are not enough even for the short skew](https://arxiv.org/pdf/1502.02595); the table is kinder to them.)

---

## 4. How the surface moves with spot and time

### 4.1 The rules in plain words

The index falls 1%. What happens to volatility?

- **Sticky strike:** each *strike* keeps its volatility. At-the-money volatility rises, because the new ATM strike sat higher on the skew.
- **Sticky delta / moneyness:** each *distance from the index* keeps its volatility. ATM volatility does not change.
- **Sticky local volatility:** ATM volatility rises about twice as much as under sticky strike.
- **Reality:** something in between, plus noise.

Bergomi's **skew-stickiness ratio** puts them on one scale:

`R = (change in ATM volatility per unit log-move) ÷ (ATM skew)`

with R = 0 for sticky moneyness, 1 for sticky strike, and 2 for local volatility. So `ΔIV_atm ≈ R × skew × ln(F_new / F_old)`.

### 4.2 What has been measured

| Source | Market and data | Expiry | R |
|---|---|---|---|
| [Che & Das 2026](https://arxiv.org/pdf/2608.12493) (JPMorgan) | S&P 500, daily, 2021–2026 | 1 month | **1.44** (the index move explains 80% of the change) |
| same | | 3, 12, 24 months | 1.34, 1.11, 1.01 |
| [Gatheral, slides 2023](https://mfe.baruch.cuny.edu/wp-content/uploads/2024/03/SSR-QuantMinds-2023.pdf) | S&P 500, rolling windows | 1 month to 1 year | 0.9 to 1.7 |
| [Vargas, Dao & Bouchaud 2013](https://arxiv.org/pdf/1311.4078) | S&P 500, DAX | "small" maturities | above 2 |
| [A practitioner's blog, 2026](https://taleoftwotails.substack.com/p/spx-and-vix-volatility-surface-dynamics) | S&P 500, 2007–2026 | 1 month to 1 year | 1.35 to 1.45 |
| [NIFTY surface project, 2026](https://github.com/Dhirajdas18/implied-vol-surface) (unreviewed) | **NIFTY**, daily closes, 2015–2026 | 30 days | **1.40** (1.51 in 2021–2026) |

All [shown]. Theory for very short expiries says 2 for ordinary stochastic volatility and [H + 3/2 for rough](https://arxiv.org/pdf/2609.38230); Gatheral concludes the data fit neither.

**The gap that matters to you: I found no published R for options with less than a week left, none for moves over minutes or hours, and none for SENSEX.** Extrapolating is not safe. NIFTY's 30-day ATM volatility rises 0.55 points per 1% fall. Carried to 1¼ days with skew growing as `T^-0.3` (that study's within-day median) it is about 1.4 points; with Hull and White's `1/√T` it is about 2.7. The two readings differ by a factor of two. [inferred] Your per-second and one-minute chains can settle it.

### 4.3 Hull and White, and what it says about the rules

[Hull and White (2017)](https://web.archive.org/web/2018id_/http://www-2.rotman.utoronto.ca/~hull/DownloadablePublications/Optimal%20Delta%20Hedging.pdf) fit the expected change in an option's IV as

`E[ΔIV] = (a + b·δ + c·δ²) / √T × ΔS/S`,

with δ the Black-Scholes delta. Hedging S&P 500 options with it cut the variance of hedging errors, out of sample [shown]:

| Rule | Calls | Puts |
|---|---|---|
| Their empirical formula | 25.7% | 22.5% |
| SABR | 24.6% | 19.0% |
| Local volatility (R near 2) | 25.5% | 10.2% |

They excluded options with under 14 days. The index move explained about 60% of IV changes for out-of-the-money calls and much less for puts, which carry a lot of noise of their own [shown].

### 4.4 Shape, not only height

- On NIFTY, predicting the next day's 30-day smile: sticky moneyness missed by 1.07 points and sticky strike by 1.10, *a tie*. **Same shape around the new forward, plus a height shift, missed by 0.99, and by 1.16 against 1.44 to 1.47 on days that moved over 1%** ([project](https://github.com/Dhirajdas18/implied-vol-surface)) [shown]. This is the rule I recommend.
- One factor, everything up or down together, explained 86% of NIFTY's daily surface changes; term structure 7%; skew 3% [shown, same].
- A single R for all strikes is [statistically rejected](https://arxiv.org/pdf/2608.12493) for the S&P 500, but at one month the estimates run only from 1.40 to 1.56 across strikes [shown]. Good enough for version one.

### 4.5 India VIX and NIFTY

[measured here, daily closes]

| | Points per 1% index move | Fall | Rise | Explained |
|---|---|---|---|---|
| India VIX, 2021–2026 | −0.69 | −0.96 | −0.40 | 43% |
| US VIX, 2018–2026 | −1.38 | −1.67 | −1.05 | 65% |

| NIFTY day, 2021–2026 | Days | Average move | Average VIX change | Per 1% |
|---|---|---|---|---|
| Below −3% | 7 | −4.0% | +5.6 | 1.39 |
| −3 to −2% | 18 | −2.4% | +2.5 | 1.04 |
| −2 to −1% | 123 | −1.35% | +0.95 | 0.70 |
| −1 to −0.5% | 176 | −0.7% | +0.3 | 0.43 |
| +0.5 to +1% | 254 | +0.7% | −0.3 | 0.41 |
| +1 to +2% | 129 | +1.4% | −0.7 | 0.48 |

Three consequences:
- **Falls and rises need separate R values.** At five-minute steps too, the NIFTY–India VIX link is [negative and asymmetric](https://ideas.repec.org/a/jda/journl/vol.54year2020issue3pp53-68.html) (Chakrabarti & Kumar 2020) [shown, abstract].
- **More than half of India VIX's daily change is not explained by the index.** A surface that moves by a fixed rule gives false precision; the random part must be drawn too, or losses from volatility alone never appear.
- India VIX is a 30-day number. It must not be used as the volatility of a one-day option.

### 4.6 Extreme moves are not large small moves

| Day | NIFTY | India VIX before → close (high) | Points per 1% |
|---|---|---|---|
| 4 June 2024 (election) | −5.9%, low −8.5% | 20.9 → 26.8 (31.7) | 1.0 |
| 24 February 2022 | −4.8% | 24.5 → 32.0 (34.0) | 1.6 |
| 28 February 2020 | −3.7% | 17.8 → 23.2 (23.7) | 1.5 |
| 23 March 2020 | −13.0% | 67.1 → 72.0 (73.4) | 0.4 |

[measured here] From a calm start the response *per point* grows with the size of the fall. From a panicked start it shrinks, because volatility is already high. And the intraday peak can be well above the close: on 4 June 2024 nearly half the rise was gone by the close.

The sources differ on curvature. Ségonne (2015) finds the spot-volatility link [convex, best described by a quadratic, but of little effect on at-the-money volatility](https://arxiv.org/pdf/1507.00846) for the S&P 500 [shown]. The practitioner blog finds R rising from 1.36 to 1.51 in moderate drawdowns and falling back in deep ones [shown]. NIFTY's table above is clearly curved in points. Fit a curve, cap it by the starting level, and treat anything beyond −5% as a *stress scenario*, since NIFTY has had six such days since 2018, five of them in 2020.

The market halts at index moves of [10%, 15% and 20%](https://www.nseindia.com/static/products-services/equity-market-circuit-breakers); paths must stop there [shown, search extract].

### 4.7 The recipe, with numbers

For each path and step:

1. New forward F′; time left on the variance clock.
2. Shape: today's smile read at the same scaled distance from F′.
3. Height: add `R(days left, direction) × skew × ln(F′/F)`, capped.
4. Add the residual height and skew changes that occurred in the same past block.
5. Check g(k) ≥ 0; price; apply a spread that widens with volatility.

*Example.* NIFTY 25,447, Monday 09:45, Tuesday expiry. An **invented** but plausible smile: ATM 12%, the 25,000 put at 17.3%, the 24,700 put at 24.5%. The index falls to **25,127 by noon**. [worked here]

| Rule | ATM IV | 25,000 put (was ₹4.0) | 24,700 put (was ₹2.4) |
|---|---|---|---|
| Flat 12% | 12.0% | ₹20.9 | ₹0.2 |
| Sticky moneyness (R = 0) | 12.0% | ₹24.6 | ₹3.0 |
| **Same shape + height, R = 1.4** | 14.1% | **₹33.9** | **₹5.6** |
| Same shape + height, R = 2 | 15.0% | ₹38.1 | ₹7.0 |
| Sticky strike | 15.1% | ₹44.5 | ₹16.0 |

- Flat volatility says the far put *lost* 90% of its value in a sell-off. You were right to forbid it.
- Someone short the 25,000 put loses ₹17 under the first rule and ₹40 under the last. **The rule matters as much as the path.**
- Sticky strike lands above R = 2 here because on a curved smile it slides up the steep put wing. "Sticky strike means R = 1" holds only for small moves. That is why I shift the height rather than slide the curve.

---

## 5. The two routes

**(a)** One arbitrage-free model gives paths and prices together. **(b)** Paths from history, and a fitted surface moved by a rule.

| Question | (a) One model | (b) History + moved surface |
|---|---|---|
| Matches the chain at the start | No: 0.5 points on one expiry, 1.9 across a week, with 17 parameters | Yes, to within the spread |
| Path probabilities | Risk-neutral, unless risk premia are added by assumption | Real-world |
| Surface dynamics | Dictated by the model, often wrongly (R near 2 where 1.4 is measured) | Measured |
| Consistent between path and price | Yes | **No** |
| Far wings after a big move | Smooth, but inherits the starting misfit | Right start; error comes from the rule |
| Parameters to maintain | 8 to 17, refitted constantly | 4 for the filter, R per bucket, 5 per smile |
| Fake average profits | Impossible before costs | **Possible: the main danger** |

**How wrong at the wings.** For (a), see 3.4. For (b), three layers: about 1 point beyond the last quote at the start; about 1 to 1.2 points a day from the rule (30-day NIFTY); and unknown for weeklies. All in volatility points, medians or averages, from the sources above.

**Someone has built (b) properly.** François and co-authors combine a five-factor surface, a GARCH index and a copula. Over 2007–2020, their five-day risk limits for S&P 500 straddles and strangles [passed 17 of 24 coverage tests](https://memento.epfl.ch/public/upload/files/Franoispaper.pdf), with the misses small in size [shown]. The worst misses were on the shortest options, one month: 2.9% breaches where 5% was expected, so the range was too wide on that side. Cohen et al. reach the same verdict on option books with a neural version [shown].

**Arbitrage inside (b).** Moved surfaces can break no-arbitrage. Cont and Vuletić found only [65% of three-month scenarios from a simple factor model were clean](https://ora.ox.ac.uk/objects/uuid:77eb224d-55b8-4b39-bd79-306f469a1159/files/s9306t071z), and fixed it by giving bad scenarios low weight [shown]. Real quotes break it too: 20% of their market dates did.

**Cost of 1,000 paths × 100 strikes × 100 steps, about 10 million prices** [measured here, one core, numpy]:

| | Time |
|---|---|
| Generating the paths | 0.003 s |
| Route (b): smile + Black formula | **0.42 s**, 42 ns an option |
| Route (a): Heston by a 128-term cosine sum, priced directly | 89 s; far less with a precomputed grid |

Cost does not decide this. A strategy needs only its own few strikes at each step, so one-minute steps for the rest of the day are affordable. That is better than 100 coarse steps, because stops trigger *between* steps.

**How many paths?** With 1,000, a true 5% chance reads as 5% ± 1.4 points, and a true 1% as 1% ± 0.6. Use 10,000 for any probability shown; draw a few dozen.

**Verdict:** (b) for the product, and a small version of (a) as a check on it. Where the two disagree by more than the spread, the tool should say so.

---

## 6. Validation on past days

Test the two parts separately, then together. Otherwise a good path model hides a bad surface rule.

| Test | How | Pass means |
|---|---|---|
| **Surface rule alone** | At past time t, fit the chain. Feed in the index's *actual* move to t+h. Compare predicted prices with the real chain | Beats flat, sticky strike and sticky moneyness, in volatility points, rupees and share inside bid/ask; by days left, size and direction |
| **Coverage** | Share of outcomes inside the 50, 90 and 98% ranges | Matches within sampling error |
| **PIT histogram** | Position of each outcome in its forecast distribution, 0 to 1 | Flat. U-shaped = too narrow; hump = too wide |
| **CRPS** | `E|X − y| − ½E|X − X′|` | Lower than GBM and plain history |
| **Whole tool** | Predicted P&L range of standard straddles, strangles and spreads against what happened | Correct coverage of *strategy* losses |

A flat PIT is [necessary but not sufficient](https://sites.stat.washington.edu/people/raftery/Research/PDF/Gneiting2007jrssb.pdf): a forecaster who ignores today entirely can have one (Gneiting, Balabdaoui & Raftery 2007) [shown]. So also check it separately for calm and wild days, morning and afternoon, expiry days and others.

**How much can be proved?** [worked here]

| Independent days | Expected breaches of a 1% line | 95% range |
|---|---|---|
| 80 (per-second chains so far) | 0.8 | 0 to 2 |
| 2,195 (daily NIFTY since 2018) | 22 | 13 to 31 |

The tail cannot be validated on four months of data, however many seconds they hold. Use the one-minute history for the tails and the per-second chains for the surface rule.

**Traps.**
- *Look-ahead:* an intraday volatility curve, R, or GARCH fit estimated over the whole sample; the day's closing India VIX used at 09:45; candles stamped at the start of their minute; a strike list taken from later in the day.
- *False independence:* forecasts every minute of one day are one observation, not 375. Resample whole days for error bars.
- *Stale prices:* last trades of far strikes are not quotes. Check against bid and ask wherever they exist.
- *Broken regimes:* settlement rules changed twice in 2026; earlier data need their own payoff.
- *Overfitting:* R by days left × time of day × direction × size quickly gives more cells than days. Start with few cells, fix them before looking, and hold out a final year untouched.
- *Judging by looks:* realistic-looking paths prove nothing. See the diffusion model in 1.9.

---

## 7. What can honestly be claimed

**Can be said, once section 6 passes:**
- "In 10,000 paths built from NIFTY's past moves, scaled to today's volatility, this strategy lost more than ₹X in 7% ± 0.5%."
- "Option prices imply 11% for the same event." Side by side.
- "Most losing paths share this: a fall below 25,100 before noon."
- "If the index falls 3% by 14:00 and volatility behaves as it has, the loss is about ₹Y, between ₹Y₁ and ₹Y₂."
- "On past days, our 90% range held 89% of the time (n = …)." This line belongs on the screen, always.

**Cannot be said:**
- "The chance of this path is 4%." No single path has a chance.
- "This strategy has positive expected value." The average is our assumption about the volatility premium (section 2).
- Anything about direction.
- A probability for a −8% day. Only six days since 2018 were −5% or worse; show the scenario, not a number.
- That the far wing's price is exact, or tradable at that size.
- Anything about events never seen in the sample.

**Two sources of error to show, not one:** sampling error (± from the number of paths) is small and easy; *model* error is bigger. Show it by rerunning with R at its low and high estimates and volatility up and down 20%.

In the United States, a tool showing the likelihood of investment outcomes must [state its method, limits and key assumptions, and say its projections are hypothetical and not guarantees](https://www.finra.org/rules-guidance/rulebooks/finra-rules/2214) [shown]. It does not bind you, but it is a good model for the wording. I did not check what SEBI requires. The base rate is sobering: about [88% of individual traders](https://www.sebi.gov.in/sebi_data/attachdocs/aug-2026/1787233601328.pdf) in India's equity derivatives lost money in FY26 [shown]. The honest value of this tool is in seeing a loss *before* taking the position.

---

## 8. Comparison of the methods

Cost is to fit and run at your scale. "Short skew" is its ability to match options with 0 to 5 days left. The ratings are my judgement from the evidence above.

| Method | Parameters | Probabilities | Clustering | Gaps, tails | Short skew | Cost | Use here |
|---|---|---|---|---|---|---|---|
| GBM | 1 | either | no | no | none | trivial | yardstick |
| Plain or block bootstrap | block length | real-world | in blocks | yes, up to the worst seen | n/a | trivial | yardstick |
| **Filtered historical** | 4 + the pool | real-world | yes | yes, scaled | n/a, uses the chain | low | **version 1** |
| Merton / Kou | 4 / 5 | from the fit | no | yes | good, one expiry | low | challenger |
| Heston | 5 | risk-neutral | yes | no | poor | medium | no |
| Bates | 8 | risk-neutral | yes | yes | good on one expiry, weak across a week | medium | version 2 challenger |
| SABR | 3 per expiry | risk-neutral | no reversion | no | fair | low | alternative smile fit |
| Local volatility | a whole surface | risk-neutral | no | no | exact today, wrong tomorrow | medium | no |
| Local-stochastic | 5 + a surface | risk-neutral | yes | optional | exact today | high | no |
| Rough | 3 to 9 | risk-neutral | yes | no | disputed | high | no |
| Regime switching | 4 to 6 | real-world | coarse | partly | n/a | low | no |
| ML generators | thousands | real-world | learned | often too narrow | learned | high, needs years | later |
| **Surface factors + GARCH + copula** | tens, by regression | real-world | yes | yes | starts at the chain | medium | **version 2** |

---

## 9. Open questions for you

1. **Whose probability goes on the screen:** history's, the options', or both? I recommend both, labelled.
2. **How far ahead?** To the day's close, to expiry, or a fixed number of days? Overnight paths need the gap pool and a weekend rule.
3. **Do the one-minute candles hold bids and asks, or only trades?** If only trades, the wings before September 2026 can be tested only loosely.
4. **How were the stored IVs computed:** which forward, and calendar or trading time? Mixing conventions would corrupt R. I would recompute them from prices.
5. **May R be measured before anything is built?** By days left, horizon and direction, for NIFTY and SENSEX. It is the one number the literature does not supply, and your rule against invented defaults means 1.4 may not simply be assumed.
6. **Which stress cases, and who chooses them?** A fixed list keeps results comparable; a free choice is more useful to a trader.
7. **How are exits filled in an imagined future?** At the moved mid, or across a spread that widens as volatility rises? The second is honest and makes results worse.
8. **How should stops behave?** Checked every minute, or allowed to trigger between minutes?
9. **Should events be marked?** On Budget, RBI and election days history understates and the options know better. A calendar, or a warning whenever the chain is far above history?
10. **May SENSEX borrow NIFTY's tail history?** Its options data start in 2023, so its extremes are few.

---

## 10. What I could not verify

- R for expiries under a week, for intraday horizons, or for SENSEX: no source found.
- Any peer-reviewed study of NIFTY's *weekly* smile dynamics. The most useful NIFTY evidence is a personal project a month old, with no reviewers and closing prices only. Its R agrees with the S&P 500 figures, which is some comfort.
- Full texts of the papers marked "abstract" or "search extract" below.
- The original paper of Bourgey, Delemotte and De Marco (2024) on short-maturity R is paywalled. Its abstract says models calibrated to the same smile miss the market's R.
- BSE's own settlement circular for SENSEX. The SEBI circular covers all exchanges.
- Speeds other than my own timing. Production Rust will differ.

---

## 11. Sources

**Read in full or in the relevant parts**

| Source | What it gave |
|---|---|
| [Bandi, Fusari, Gazzani & Renò 2026, Ultra-short-term volatility surfaces](https://arxiv.org/pdf/2603.29430) | Errors of rival models on options under a week; oscillating ATM term structure |
| [Bandi, Fusari & Renò 2024, 0DTE option pricing](https://portal.northernfinanceassociation.org/viewp.php?n=2240145012) | 0DTE pricing within bid/ask for 80% of options |
| [Che & Das 2026, Beyond the skew-stickiness ratio](https://arxiv.org/pdf/2608.12493) | R by expiry and strike for the S&P 500 |
| [Gatheral 2023](https://mfe.baruch.cuny.edu/wp-content/uploads/2024/03/SSR-QuantMinds-2023.pdf), [2024 slides](https://jgatheral.github.io/assets/slides/SSR-Quantminds-2024.pdf) | Definition and history of R; the clash with theory |
| [Vargas, Dao & Bouchaud 2013](https://arxiv.org/pdf/1311.4078) | R above 2 at small maturities; limits 2 and 1 |
| [Fukasawa, Maeda & Ogiwara 2026](https://arxiv.org/pdf/2609.38230) | Short-maturity limit H + 3/2 |
| [Hull & White 2017](https://web.archive.org/web/2018id_/http://www-2.rotman.utoronto.ca/~hull/DownloadablePublications/Optimal%20Delta%20Hedging.pdf) (archived author copy) | The minimum-variance delta, and the rules compared |
| [Ségonne 2015](https://arxiv.org/pdf/1507.00846) | Convexity of the spot-volatility link |
| [Hagan et al. 2002](https://iphone.next-finance.net/IMG/pdf/pdf_SABR.pdf) | Local volatility's smile moves the wrong way |
| [François et al. 2024](https://memento.epfl.ch/public/upload/files/Franoispaper.pdf) | Route (b) built and backtested |
| [Cont & Vuletić 2022](https://ora.ox.ac.uk/objects/uuid:77eb224d-55b8-4b39-bd79-306f469a1159/files/s9306t071z) | Arbitrage in simulated surfaces, and reweighting |
| [Cohen, Reisinger & Wang 2022](https://arxiv.org/pdf/2202.07148) | Option-book risk: neural model against FHS |
| [Buchegger & Gonon 2026](https://arxiv.org/pdf/2608.22478) | A diffusion model's ranges are too narrow |
| [Ericson et al. 2024](https://arxiv.org/pdf/2401.10370) | Deep generators against history and GARCH |
| [Andrès, Boumezoued & Jourdain 2025](https://arxiv.org/pdf/2312.15950) | Implied volatility depends on the path, not only the end point; for version 2 |
| [Abi Jaber & Li 2025](https://arxiv.org/pdf/2401.03345) (abstract and introduction) | Rough models against ordinary ones |
| [Shackleton, Taylor & Yu 2010](https://eprints.lancs.ac.uk/id/eprint/45542/1/10.pdf) | History against options by horizon; mixtures |
| [Crisóstomo & Couso 2017](https://www.cnmv.es/DocPortal/Publicaciones/MONOGRAFIAS/DT67en.pdf) | Fifteen density forecasts compared |
| [Gurrola-Perez & Murphy 2015](https://www.bankofengland.co.uk/-/media/boe/files/working-paper/2015/filtered-historical-simulation-value-at-risk-models-and-their-competitors.pdf) | Weaknesses of filtered history |
| [Almeida, Freire & Hizmeri 2025](https://fmai.memberclicks.net/assets/docs/Derivatives2025/Almeida.pdf) | The 0DTE variance premium |
| [Chong & Todorov 2024](https://economics.smu.edu.sg/sites/economics.smu.edu.sg/files/economics/pdf/Seminar/2024/20241212.pdf) (abstract and introduction) | 0DTE prices agree with spot volatility |
| [Todorov & Zhang 2024](https://www.kellogg.northwestern.edu/faculty/todorov/htm/papers/odp.pdf) | The intraday clock read from options |
| [Merino et al. 2018](https://arxiv.org/pdf/1906.06930), [Figueroa-López & Ólafsson 2016](https://arxiv.org/pdf/1502.02595) (introductions) | Heston, jumps and the short-dated skew |
| [Gatheral & Jacquier 2014](https://arxiv.org/pdf/1204.0646) | SVI, SSVI and no-arbitrage conditions |
| [Corbetta et al. 2019](https://arxiv.org/pdf/1804.04924) | Robust SSVI fitting; trouble at the shortest expiries |
| [Gneiting, Balabdaoui & Raftery 2007](https://sites.stat.washington.edu/people/raftery/Research/PDF/Gneiting2007jrssb.pdf) (parts) | Calibration, sharpness, limits of the PIT |
| [Singh & Gangwar 2018](https://mpra.ub.uni-muenchen.de/89689/1/MPRA_paper_89689.pdf) | NIFTY futures' hourly volatility |
| [NIFTY surface project, D. Das 2026](https://github.com/Dhirajdas18/implied-vol-surface) (unreviewed) | The only NIFTY measurements of R, fits, tails and arbitrage I found |
| [Tale of Two Tails, 2026](https://taleoftwotails.substack.com/p/spx-and-vix-volatility-surface-dynamics) (blog) | R in falls, rises and drawdowns |
| [SEBI circular, 15 October 2026](https://www.sebi.gov.in/sebi_data/attachdocs/oct-2026/1792079571420.pdf) | Settlement on expiry day |
| [SEBI study, August 2026](https://www.sebi.gov.in/sebi_data/attachdocs/aug-2026/1787233601328.pdf) | Share of traders who lose |
| [FINRA Rule 2214](https://www.finra.org/rules-guidance/rulebooks/finra-rules/2214) | Disclosures for outcome-simulation tools |

**Abstract, listing or search extract only**

| Source | What it gave |
|---|---|
| [Andersen, Fusari & Todorov 2017](https://www.nber.org/papers/w21491) | Jump risk in weekly options |
| [Dumas, Fleming & Whaley 1998](https://www.nber.org/papers/w5500) | Local volatility out of sample |
| [Bliss & Panigirtzoglou 2004](https://econpapers.repec.org/RePEc:fip:fedhwp:wp-01-15) | Risk-aversion adjustment |
| [Borovička, Hansen & Scheinkman 2016](https://arxiv.org/abs/1412.0042) | Real probabilities cannot be read from prices alone |
| [Bhat, Pandey & Rao 2024](https://econpapers.repec.org/RePEc:wly:jfutmk:v:44:y:2024:i:8:p:1320-1337) | NIFTY option returns by day and night |
| [Chakrabarti & Kumar 2020](https://ideas.repec.org/a/jda/journl/vol.54year2020issue3pp53-68.html) | NIFTY and India VIX at five minutes |
| [Engle & Sokalska 2012](https://ideas.repec.org/a/oup/jfinec/v10yi1p54-83.html) | Three-part intraday volatility |
| [Vuletić & Cont 2024, VolGAN](https://ora.ox.ac.uk/objects/uuid:001da2f7-8b4d-45b4-bb1c-cf456af000e3) | A generator of surfaces |
| [Alfeus & Mokone 2026](https://papers.ssrn.com/sol3/Delivery.cfm/6802138.pdf?abstractid=6802138&mirid=1) | The case for rough models at 0DTE |
| [Kou 2002](https://www.ipam.ucla.edu/abstract/?tid=4269), [Politis & Romano 1994](https://gnosis.library.ucy.ac.cy/handle/7/57533), [Guyon & Henry-Labordère](https://www.risk.net/derivatives/2135540/being-particular-about-calibration) | Definitions |
| [Cboe VIX1D methodology](https://cdn.cboe.com/resources/indices/governance/Volatility_Index_Methodology_Cboe_1-Day_Volatility_Index.pdf), [NSE circuit breakers](https://www.nseindia.com/static/products-services/equity-market-circuit-breakers), [Goodreturns on NIFTY's close](https://www.goodreturns.in/classroom/2013/09/how-is-the-cnx-nifty-closing-price-calculated-207553.html) | Exchange rules |

---

## Appendix: how my own numbers were made

- **Data:** Yahoo Finance daily open, high, low and close for ^NSEI, ^INDIAVIX, ^GSPC and ^VIX, to 24 December 2026, cleaned only by dropping empty and repeated rows.
- **Counts of large falls** use simple returns; the normal comparison and kurtosis use log returns.
- **Overnight share:** variance of `ln(open/previous close)` over that plus the variance of `ln(close/open)`. NIFTY's open is the first index value after the pre-open auction, so some of the reaction to news may be counted as intraday. Yahoo's S&P 500 opens are approximate, so that 29% is a rough figure.
- **India VIX response:** least squares of the VIX change in points on the index's log return, once with one slope and once with separate slopes for falls and rises.
- **Forecast check (1.10):** non-overlapping forecasts, 2,195 of one day and 439 of five; 4,000 draws each; scaling factors and pools use only earlier days; GJR-GARCH refitted each January on all earlier data from June 2009; surprises centred on zero, so no drift. The KS test ignores that parameters were estimated.
- **Worked examples:** Black's formula with no interest. The smile is `12% − 1.2k + 100k²`, held flat beyond |k| = 0.032; time left follows the variance clock of 1.1.
- **Timing:** numpy, one core, one run.

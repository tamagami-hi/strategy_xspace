# What-if simulation of index option books: how it is done in production

Research of 25 December 2026. A second report covers the mathematics of path and volatility models; here a model is named only to say who uses it and how.

**How each claim is marked**

- **[S]** I opened the source and read the passage.
- **[X]** I saw it only in a search engine's extract of the page (the site refused automated reading, or is paywalled). Weaker.
- **[C]** My own calculation. The method is stated beside it.
- **[I]** My inference.
- "Not found" means I looked and found nothing. It does not prove the thing does not exist.

---

## The one-page answer

**How the professionals do it.** They do two separate things, and keep them apart.

1. **A fixed stress grid, with no probabilities.** Take the book as it is now. Move the index by fixed steps, move volatility by fixed steps, reprice every option in full, and read the worst cell. Clearing houses, the Basel rules, the Federal Reserve's bank reports and at least one large option market maker (Optiver, 2014 slides) all work this way. It answers "what is the worst that this size of move does to me".
2. **Simulated scenarios, with a loss distribution.** Take real past returns, rescale them to today's volatility, and revalue the book under each ("filtered historical simulation": CME SPAN 2, SEBI's stress tests, Eurex), or draw thousands of scenarios from a fitted model (OCC: 10,000). It answers "how bad is the bad tail".

Three habits are worth copying. **Options are repriced in full**, not estimated from Greeks. **Volatility is moved as well as the index**: grids try it both up and down, simulations tie it to the index move, and short expiries are moved more than long ones (OCC measured one-week volatility moving about twice as much as one-month). **The simulation is tested against what then happened**: clearing houses do this; ordinary grids seldom are.

**What nobody seems to offer.** I found no broker or vendor tool, Indian or foreign, that runs a trader's own rules (stops, targets, adjustments, re-entries) through many simulated forward paths of the index with a moving volatility surface. Tools stop at a payoff curve with sliders, or shuffle past trades. One open-source Rust library does part of it. So the idea fills a real gap, and there is no finished product to copy.

**What fits one trader on one server.** Computing is not the obstacle. 2,000 paths, one step a minute from 09:45 to 15:15, four legs, is 2.6 million option prices: about a tenth of a second on one core at the speed a common Rust crate publishes [C]. The hard parts are the volatility move, the fills in a fast market, and honesty about probabilities.

**A small first version should contain**

1. The **stress grid**: index × volatility × time, full repricing, with the official NSE and SEBI shocks marked on it. No probabilities.
2. **About 2,000 paths** by filtered historical simulation from your own NIFTY and SENSEX history, using only data before the chosen moment, plus a short list of **named extremes** kept separate and never given a probability.
3. A **three-number volatility move** per step: level (tied to the index move, plus its own noise), skew (tied to level), and a term rule that moves short expiries more.
4. **Your existing strategy engine** run on each path, so stops and re-entries behave exactly as in a backtest.
5. **Spreads that widen** with the size and speed of the move, and stops that fill at the next price, not at the trigger.
6. Results as **counts out of 100 paths with their error**, the losing paths grouped, and one plain rule for what they share.
7. **A calibration check before any probability is shown**: run the tool at hundreds of past moments and see how often reality fell inside its bands. You own the replay data for this. Most tools never do it.

**Leave out of the first version:** neural generators, fitted stochastic-volatility models, GPU work, one-second paths for whole days, importance sampling, exact margin on every path, and any single "probability of profit" headline.

**The warning that matters most.** The fund LJM lost over 80% on 5 and 6 February 2018. According to the US regulator's complaint, its own system had been printing historical scenarios with far larger losses than it told investors, and its managers did not use them [S]. The commonest failure is not a weak model. It is a tool whose bad news is easy to ignore.

---

## 1. How market makers, banks and hedge funds do it

### The grid (also called "spot ladder", "risk slides", "scenario matrix")

A table. Rows are index moves, columns are volatility moves, each cell is the book's profit or loss after repricing everything. Direct evidence:

- **Optiver** (group head of risk, conference slides, 12 November 2014): market-risk limits are set on "scenario exposures and ATM Greeks", with very conservative stress levels; scenario exposures, results and Greeks are watched in real time; value-at-risk is used only for risk capital. [S] [slides](http://www.topquants.nl/wordpress/wp-content/uploads/2015/01/Van-Gulik-Risk-management-at-Optiver.pdf). The slides are twelve years old. Its present public page still names stress testing, limits and live monitoring, without detail [S] [page](https://www.optiver.com/what-we-do/control-risk/).
- **Large US banks** report a schedule named "Equity Spot-Vol Grid" to the Federal Reserve. In the edition I read (July 2020) the neighbouring equity table asks for full revaluation with shocks down to at least −50% and gaps no wider than 25%; the commodity grid says to shock the entire volatility surface and every spot price together, then reprice; and "slides" elsewhere may be reported only if they come from full revaluation, not from scaling a sensitivity. [S] [instructions](https://www.federalreserve.gov/reportforms/formsreview/FRY-14Q_Instructions.pdf). The text of the equity grid's own page was missing from that edition.
- **Basel rule MAR40.81 to 40.85**: for options under the simplified method, a matrix per underlying, ±8% for equities in at least seven equal steps, volatility ±25%, capital equal to the largest loss in the matrix. [S] [chapter](https://www.bis.org/committees/bcbs/basel-framework/81335/chapter-no-footnotes.pdf)
- **Hedge funds**: only indirect evidence. A job advertisement at Jain Global (London; listed in October, year not shown) describes a platform that computes the volatility Greeks across every book and delivers exposures and limits in near real time, with data kept for "stress replays". [S] [advert](https://huntukvisasponsors.com/job/equity-derivatives-risk-developer-m1jl0qzidl0s)

**What is not public:** any firm's actual shock sizes, limits or volatility rules. For Jane Street, SIG, IMC and Citadel Securities I found nothing usable about scenario methods.

### Full repricing or Greeks?

Both, for different jobs. Greeks are for hedging and for explaining the day. Full repricing is for large moves.

| Evidence | Finding |
|---|---|
| Lund University thesis with Scila AB, June 2026 [S, abstract] [link](https://lup.lub.lu.se/student-papers/record/9243223/file/9243249.pdf) | With second-order terms, Greeks track full repricing closely on average for option-heavy portfolios; what error remains comes from option curvature |
| Talos, August 2023 [S] [link](https://go.talos.com/rs/545-ATY-448/images/Talos_Risk%20Measurement%20of%20Digital%20Asset%20Options_Aug%202023.pdf) | Delta alone gives a distribution that is too narrow; full repricing needed for options |
| Federal Reserve, Basel [S] | Full revaluation required or preferred |

"Close on average" hides the case you trade. A worked example [C]: index 25,447, flat 12% volatility, Black-76, points per unit, short strangle 24,950 put and 25,950 call.

| Expiry | Shock | Full repricing | Delta, gamma, vega | Full repricing, volatility left unchanged |
|---|---|---:|---:|---:|
| 2 days | −2%, vol +5 points | −129 | −46 | −92 |
| 2 days | −3%, vol +8 | −315 | −99 | −276 |
| 7 days | −2%, vol +5 | −202 | −189 | −123 |
| 7 days | −3%, vol +8 | −388 | −381 | −282 |

At seven days the Greeks are fine and the volatility assumption is what matters. At two days the Greeks show a third of the loss. For a tool about weekly options, always reprice in full.

### How volatility is moved with the index

This is where production practice is most useful to you.

**With the index level.** Coremont, whose research note on this I could read, tested three rules on 14 indices from November 2019 to July 2020, for expiries from one week up [S] [note](https://www.coremont.com/wp-content/uploads/2022/05/Coremont-Equity-Implied-Volatility-Dynamics-September-2020.pdf):

- *Sticky strike*: each strike keeps its volatility. The long-standing habit in equity options.
- *Sticky delta*: the smile travels with the index. A poor choice for equities, except very long expiries in Asia-Pacific.
- *Sticky surface*: at-the-money volatility slides along the skew while the smile keeps its shape in normalised strikes. Best or equal best up to two years, with sticky strike a close second.
- **All three did poorly in the high-volatility period.** No Indian index was in the sample.

The same note says where a firm uses the chosen rule: in its scenarios, in its Greeks, and in its daily P&L explanation. They should agree.

**Along the expiries.** Four independent sources say that one flat shift for all expiries is wrong:

| Who | Rule for short expiries |
|---|---|
| OCC, filing of December 2024 [S] [link](https://www.govinfo.gov/content/pkg/FR-2024-12-06/html/2024-28538.htm) | Had applied the one-month shock to everything shorter. Its data showed one-week at-the-money volatility moving about twice as much for SPX, RUT, QQQ, AAPL and TSLA. Moved to a square-root-of-time rule below one month for non-S&P products |
| Optiver 2014 [S] | "Weighted vega": vega scaled by expiry before it is added up |
| Interactive Brokers [X] [link](https://www.interactivebrokers.com/support/faq/content/vr-t-time-decay-term-1179664607) | A term function, VR(T), because short-dated volatility moves more |
| Deribit [X] [link](https://static.deribit.com/files/DeribitPortfolioMarginModel.pdf) | Volatility shock scaled by a power of time, 0.3 below 30 days in recent settings |

What the two formulas mean as a multiple of the 30-day shock [C]:

| Days to expiry | 14 | 7 | 3 | 1 |
|---|---:|---:|---:|---:|
| (30/days)^0.3 | 1.26 | 1.55 | 2.00 | 2.77 |
| (30/days)^0.5 | 1.46 | 2.07 | 3.16 | 5.48 |

They disagree widely at one to three days, which is where you trade. NIFTY's own exponent should be measured from your data, not borrowed [I].

**The skew.** OCC's S&P 500 model is the best public recipe I found, because it is small. It simulates one number, the one-month at-the-money volatility, jointly with the index; spreads it to other expiries by a power law plus noise; then sets the skew change by a regression on that volatility change plus noise; then adds both to today's fitted surface. [S] [filing, February 2022](https://govinfo.gov/content/pkg/FR-2022-02-11/pdf/2022-02913.pdf). CME's SPAN 2 instead uses SABR, a four-parameter smile, to generate skew scenarios for equity options. [S] [filing, October 2024](https://cftc.gov/filings/orgrules/rules1002246599.pdf)

### P&L explain

Each day a desk splits its profit into what delta, gamma, vega and time predicted, and an unexplained rest. A large rest means the model is missing something. Under the newer Basel rules this becomes a test: the risk model's daily profit is compared with the desk's own over 250 days, each quarter [X] ([MathWorks summary](https://www.mathworks.com/help/risk/profit-and-loss-attribution-workflow.html)). For your tool the same idea is cheap: replay a past day, feed in the index move that happened, and compare the predicted option prices with the recorded ones.

### How often

| Who | Frequency |
|---|---|
| Optiver (2014) | Real time [S] |
| Interactive Brokers Risk Navigator | Reports refresh every 10 seconds, except the price-and-volatility grid [X] |
| OCC | Margins recalculated with new prices every 20 minutes in the day; a full simulation overnight [S] [order, April 2025](https://www.govinfo.gov/content/pkg/FR-2025-04-09/html/2025-06041.htm) |
| Indian clearing corporations | Credit stress tests daily [S] |

---

## 2. Exchange and clearing methods

These are public and exact, so they are the safest thing to borrow. They answer the clearing house's question, "what could this account lose before we can close it", not yours.

### India: NSE Clearing and the Indian Clearing Corporation

SEBI sets the minimum for all clearing corporations, and says its stress methods apply uniformly to them. I read SEBI's rules, not a separate document of the Indian Clearing Corporation. Source: SEBI's draft Master Circular for Clearing Corporations, August 2026, which gathers rules in force to 30 June 2026 [S] [draft](https://www.sebi.gov.in/sebi_data/commondocs/aug-2026/Annexure_A__p.pdf); [NSE's page](https://www.nseindia.com/static/products-services/equity-derivatives-span-risk-parameter-files) agrees [S].

**Daily margin for index options**

- **Index move** ("price scan range"): six daily standard deviations × √2, and at least **9.3%** of the index (17.7% for options over nine months). The daily deviation is a weighted average with decay 0.995.
- **Volatility move**: 25% of that annual volatility, at least **4 points** (my reading of "minimum 4%").
- **Extra margin** on short options: 2% of notional; 3% if more than 10% out of the money; **2% more on expiry day**. No calendar-spread relief for the contract expiring that day.
- The result is the worst of 16 cases. NSE's two extreme cases move the index by twice the range and count 35% of the loss [X] [NSE](https://www.nseindia.com/static/products-services/equity-derivatives-nse-clearing-span).

The 9.3% floor applies whenever daily volatility is under 1.10%, or 17.4% a year [C]. So on most days NSE's range is simply ±9.3%.

**Stress tests for the settlement fund** (SEBI circular, 1 October 2024 [S] [copy](https://caalley.com/sebi24/1727788822669.pdf), and the draft above)

| Test | Index move | Volatility for repricing |
|---|---|---|
| Range-based | Scan range + 1.5σ√2, up and down | Up by 1.5 × the volatility range |
| Historical | Largest one-day rise and fall in 10 years | Not stated |
| Stressed value-at-risk | Monte Carlo with stress-period volatility **doubled**, normal returns | **Up 100%** |
| Filtered historical simulation | Past returns ÷ volatility then × volatility now (decay 0.94) | Not stated |
| Factor model | Largest 3-day NIFTY move since 2000 | **Up 100%** |

The last three use a three-day period. So the Indian regulator itself prescribes the method recommended above for paths.

### Abroad

| Method | Index | Volatility | Time | Loss taken |
|---|---|---|---|---|
| **CME SPAN** [S] [deck, 2019](https://www.cmegroup.com/clearing/files/span-methodology.pdf) | 0, ±1/3, ±2/3, ±1 of a range; two extremes at ±3 ranges | Up and down one range; up in the extremes | One look-ahead step | Worst of 16; extremes count 33% (30% on another [CME page](https://cmegroupclientsite.atlassian.net/wiki/spaces/pubsub/pages/457411520/Risk+Arrays+-+Standard)) |
| **CME SPAN 2**, equity from 18 Oct 2024 [S] | Real past returns, 5 years or more, rescaled to today's volatility, with volatility floors | SABR surface scenarios | Historical steps | At least 99.5% confidence, plus stress, liquidity and concentration parts |
| **OCC TIMS** (customer portfolio margin) [S] [notice, 2005](https://www.govinfo.gov/content/pkg/FR-2005-07-21/html/E5-3870.htm) | 10 equal steps, −8% to +6% for large broad indices | Not stated in the notice | Not stated | Worst point |
| **OCC STANS** [S] [filing, 2020](https://www.sec.gov/files/rules/sro/occ/2020/34-90763.pdf) | 10,000 joint scenarios, fat tails, volatility clustering | Simulated with the index | Two days, priced at open and close of each | Average of the worst 100, a fitted tail as well, and reruns with correlations set to 1 and to 0 |
| **Eurex Prisma** [X], stress page [S] [link](https://eurex.com/ec-en/services/risk-management/stress-testing/stress-scenarios-and-exposure-aggregation) | Filtered historical scenarios plus a stress period; stress shocks either a fixed percentage or a multiple of current volatility | Twists of the volatility grid allowed | Two days for listed fixed income | Not verified: scenario counts and the volatility rule are in a members' document |

### Where your example sits [C]

Index 25,447. At 12% annual volatility one day's standard deviation is about 192 points.

| Move | Points | Level |
|---|---:|---:|
| Your upper path, 25,787 | +340 | 1.8 daily deviations |
| Your lower path, 25,127 | −320 | 1.7 daily deviations |
| One third of NSE's range | ±789 | 24,658 / 26,236 |
| TIMS range | −2,036 / +1,527 | 23,411 / 26,974 |
| NSE's minimum range, 9.3% | ±2,367 | 23,080 / 27,814 |

Your two examples are ordinary days, not extremes. The tool needs both kinds, clearly labelled.

### What to borrow, and what not

- **Borrow**: the 16 cases as a ready grid; full repricing; the "rescale past returns to today's volatility" method; a separate extreme set that carries no probability; OCC's worst-1% average with an error allowance; volatility floors, so a quiet week does not produce a harmless-looking simulation.
- **Do not borrow the sizes as a forecast.** ±9.3% is a safety margin.
- **Do not trust NSE's volatility shock as a stress.** India VIX rose 27.70% to 26.74 on 4 June 2024 [S] [Business Today](https://www.businesstoday.in/markets/market-commentary/story/election-results-2024-india-vix-jumps-india-alliance-exceeds-expectations-432101-2024-06-04), and 42.33% to 20.37 on 5 August 2024 [X] [Business Standard](https://www.business-standard.com/amp/markets/stock-market-news/india-vix-surges-42-signals-more-turbulence-in-domestic-markets-124080501071_1.html). Those are about +5.8 and +6.1 points [C], more than the 4-point minimum, on a 30-day measure. Weekly options would move further.

---

## 3. What traders' tools offer

| Tool | What-if | Volatility handling | Probabilities | Your rules on simulated paths? |
|---|---|---|---|---|
| **thinkorswim** [S] [manual](https://toslc.thinkorswim.com/center/howToTos/thinkManual/Analyze) | Index, date, volatility; a uniform stress test on request | Adjustment per expiry; the stress test uses "sticky ratio" | At expiry | No |
| **Interactive Brokers Risk Navigator** [X] [page](https://www.interactivebrokers.com/campus/trading-lessons/using-custom-scenarios-on-a-portfolio/) | Custom price, volatility and date; a price × volatility report | Parallel shift within an expiry; term function VR(T) | Separate tool | No |
| **OptionVue** [X] | Several dates and volatilities | Choice of volatility models | Yes | Not found; no manual found |
| **OptionNet Explorer** [X] | Risk graph, historical replay | Not found | Not found | Not found |
| **ORATS** [X], blog [S] | Backtests with stops and targets | Fits level, slope and curvature | From history | No, history only |
| **tastytrade "P50"** [X] [page](https://tastylive.com/shows/the-skinny-on-options-modeling/episodes/probability-of-50-profit-12-17-2015) | Chance of reaching half the maximum profit | Not documented | Monte Carlo, 1,000 paths | One rule only, the profit target |
| **McMillan's calculator** [S] [page](https://optionstrategist.com/node/93) | Chance of *ever touching* a price, or ending beyond it | One number; normal or fat-tailed moves | Monte Carlo, 10,000 trials advised | No |
| **TradingView** [S] [October 2025](https://www.tradingview.com/blog/en/what-if-scenarios-in-options-strategy-builder-54290) | Several what-ifs overlaid: days, volatility | One shift for all | No | No |
| **MesoSim** [X] | Rule-based backtests, 5-minute data | From history | Robustness runs | Not found |
| **Sensibull** [S] | Target-date curve and payoff table | Depends on the volatility put in | Yes, formula unpublished | No |
| **Opstra** [X] | Strategy builder, historical view, volatility charts | Skew charts | Not found | Not found |
| **AlgoTest** [S] [own blog, March 2026](https://algotest.in/blog/opstra-simulator-vs-algotest-option-simulator.md), docs [X] | Replay of past days with adjustments | Replayed | Shuffles your past trades 10,000 times | No; its blog says replay is the focus |
| **NiftyTrader** [X] | Sliders for index and volatility | One shift | Yes | Not found |
| **StockMock, Tradetron** [X] | Historical replay | Replayed | Not found | Not found |
| **Streak** | Nothing relevant found | | | Not found |

**Two things called "Monte Carlo" are easily confused.** Shuffling past trades asks "what if my trades had come in another order". It creates no new market. Simulating the index asks "what if the market does something else from here". You want the second.

**What users say** (forums, so opinion):

- On Zerodha's forum a user asked how reliable Sensibull's payoff graph is. Sensibull replied on 6 January 2026 that the projection matches only if the volatility put in is right [S] [thread](https://tradingqna.com/t/payoff-graph-on-sensibull-is-not-reliable/190141). An honest answer, and the core weakness of every tool here.
- A calendar-spread holder saw the shown maximum loss grow from ₹300 to ₹6,000 to ₹30,000 over four days (June 2024) [S] [thread](https://tradingqna.com/t/sensibull-payoff-graphs-wrong-on-target-date/92019). Calendar payoffs depend on the far leg's volatility, which such tools hold fixed [I].
- Sensibull showed a 100% probability of profit on a currency futures spread, because it assumed the two forward premiums move together, and explains this itself [S] [article](https://sensibull.freshdesk.com/support/solutions/articles/43000697278-does-this-usdinr-futures-strategy-really-have-100-pop-).
- An independent replication of P50 found it leaves out hitting the stop-loss first [S] [post](https://zachlim98.github.io/me/2023-11/Improving-Tasty-p50).

---

## 4. Open-source building blocks

Checked on 25 December 2026 from GitHub, PyPI and crates.io [S].

**Rust**

| Crate | Version, date | Licence | Notes |
|---|---|---|---|
| `blackscholes` | 0.24.0, Sep 2023 | MIT | Repository claims about 35 to 40 ns a price, but about 2 µs for all Greeks. Do not compute every Greek on every step |
| `implied-vol` | 2.1.0, Oct 2026 | Non-standard on crates.io, MIT badge: check the file | Black-76 price and implied volatility, Jäckel's method, no dependencies. 450,000 downloads |
| `jaeckel` | 0.2.0, Aug 2025 | MIT | Another port of the same method |
| `regit-svi` | 2.0.0, Aug 2026 | Apache-2.0 | SVI smiles with arbitrage checks that say how strong the evidence is. Young |
| `volsurf` | 4.0.1, Sep 2026 | Apache-2.0 | Surface library, 95 recent downloads: little proven |
| `optionstratlib` | 0.24.6, Nov 2026 | MIT | The closest project. Its [backtest crate](https://docs.rs/optionstratlib-backtest/latest/optionstratlib_backtest/) runs a strategy over every simulated path until an exit rule. Values use decimal arithmetic; volatility along the path is not documented; nothing found on re-entries. Read it for ideas; do not adopt [I] |
| `RustQuant` | 0.3.1, Nov 2024 | MIT or Apache-2.0 | Broad, two years without a release |
| `rand`, `rand_distr`, `rand_xoshiro`, `rand_pcg` | 2026 | MIT or Apache-2.0 | The standard choice. Seedable |
| `sobol_burley` | 0.5.0, Jul 2023 | MIT or Apache-2.0 | Low-discrepancy numbers with a seed |
| `wide`, `pulp` | 2026 | Permissive | Several prices per instruction |
| `rayon` | 1.12.0, Apr 2026 | MIT or Apache-2.0 | One path per task |

**Others, mostly to check your numbers against**

| Project | State | Licence |
|---|---|---|
| QuantLib | 1.44.1 on PyPI, 17 Dec 2026; very active | BSD style |
| vollib | 1.0.11, Jun 2026; `py_vollib` is now only a deprecated bridge to it | MIT |
| py_vollib_vectorized | 1.0.0, Nov 2026 | MIT |
| Strata | Now under Trading Technologies on GitHub, active Dec 2026; latest release not verified | Apache-2.0 |
| FinancePy | 1.1.3, Dec 2026 | GPL-3.0 |
| arch (volatility models) | 9.0.0, Nov 2026 | NCSA |
| EMA Workbench (scenario discovery) | 3.1.0, Nov 2026 | BSD-3 |

### Making full repricing fast

- **Vectorise.** A 2022 paper priced 240 million European options in 3.06 s with plain C++, 1.16 s vectorised, 0.53 s with less precise mathematics, before using more cores [S] [paper](https://arxiv.org/pdf/2204.13740). That is about 200 to 450 million a second on one server core, in single precision.
- **Price on a grid and interpolate.** Federal Reserve staff showed this can be nearly as fast as cruder methods, but that straight-line interpolation can do more harm than the shortcut it replaces, and that grid points belong near kinks [S] [paper, 2000](https://www.federalreserve.gov/PUBS/feds/2000/200025/200025pap.pdf). Options near expiry are all kink. Use a grid for the heat map only [I].
- **Same random numbers for every strategy.** Compare two strategies on the same paths, so the difference is not noise. Long-established ([Glasserman and Yao, 1992](https://business.columbia.edu/sites/default/files-efs/pubfiles/4261/glasserman_yao_guidelines.pdf)) [X].
- **Low-discrepancy numbers** help least for long paths with stops, because the result jumps at the stop [I]. Not for version one.

**Budget** [C], one core at 40 ns a price:

| Job | Prices | Time |
|---|---:|---:|
| 2,000 paths, a step a minute, 4 legs | 2.6 million | 0.1 s |
| 2,000 paths, a step a second, 4 legs | 158 million | 6 s |
| 2,000 paths, a step a minute, 200 contracts | 132 million | 5 s |

Reprice the legs held, and the strikes the rules must look at. Keep path summaries; regenerate one path from its seed when the user opens it.

---

## 5. Running a strategy along simulated paths

**Who does this?** Carr and López de Prado (2014) proposed choosing profit targets and stops on simulated paths rather than one history, to avoid overfitting [S] [paper](https://arxiv.org/pdf/1408.1159). JP Morgan trains hedging programs on simulated markets, live for some products since 2022 [X] [Risk.net](https://www.risk.net/awards/7926411/quant-of-the-year-hans-buehler). For execution firms or backtest vendors running rule-based option strategies this way I found **no** direct evidence.

### How small must the step be?

Between two steps the simulator is blind, so a stop triggers late and at a worse price. For a smooth path, checking every Δt acts like moving the barrier away by 0.5826·σ·√Δt (Broadie, Glasserman and Kou, 1997) [X] [paper](https://ideas.repec.org/a/bla/mathfi/v7y1997i4p325-349.html).

My test [C]: short 25,450 straddle sold at 09:45, expiring at the next day's close, premium 212.7 points, 12% volatility, stop at a 30% loss, 20,000 paths, model prices with no spread. The second case adds a jump on average once in five days, of typical size 1%. These sizes illustrate; they are not fitted to NIFTY.

| Check every | Barrier shift | Smooth: average loss at stop | Smooth: worst 1% | With jumps: average | With jumps: worst 1% |
|---|---:|---:|---:|---:|---:|
| 1 s | 0.7 points | 30.3% | 30.9% | 38.3% | 174% |
| 5 s | 1.7 | 30.6% | 32.1% | 38.7% | 174% |
| 60 s | 5.8 | 32.0% | 37.6% | 40.2% | 176% |
| 300 s | 12.9 | 34.5% | 47.3% | 43.2% | 180% |

**Reading it:** going from a minute to a second changes the average stop by under 2 percentage points. Allowing jumps changes it by 8, and the worst cases several times over. Spend effort on jumps and gaps before small steps. One-minute steps are enough to start; use 5-second steps for strategies on expiry day. Five-minute steps are too coarse for stops.

### Spreads and slippage

- On 5 August 2024 before the US open, spreads on the options in the VIX widened up to 10 times; some deep out-of-the-money puts went above 80% of the mid price, against about 25% normally; quoted sizes shrank. It eased quickly once the market opened. [S] [BIS Bulletin 95](https://www.bis.org/publications/bulletin-95-anatomy-vix-spike-august-2024.pdf)
- ORATS assumes a fill at 75% of the spread for one leg, falling to 53% for four [S] [post](https://orats.com/blog/help-my-backtest-isnt-working). These are normal-market figures for US options.
- I found **no** published measurement of NIFTY or SENSEX option spreads in fast markets. If your archive holds bid and ask, it is better evidence than anything I found: measure spread against recent index move, distance from the money and time to expiry.
- Until measured, offer three settings, normal, 3 times and 10 times the current spread, and show how the answer changes [I].

### Indian rules the simulator must know

1. **Settlement is now an average.** From **7 December 2026** an expiring index option settles on the index built from its shares' volume-weighted average prices over the last 30 minutes of continuous trading, and stops trading at 15:30; other index contracts trade to 15:45 [S] [SEBI circular, 15 October 2026](https://www.sebi.gov.in/sebi_data/attachdocs/oct-2026/1792079571420.pdf). From 3 August until then it settled on the closing auction. So on expiry afternoon the payoff depends on the path's **average from 15:00**, not its last point: a late spike matters less, and pricing to the last point is wrong. Past days need the rule of their own date.
2. **No stop-loss market orders on options**: NSE since 27 September 2021 [S] [Zerodha](https://zerodha.com/marketintel/bulletin/305785/stop-loss-market-sl-m-orders-blocked-for-index-options), BSE since 9 October 2023 [S] [Outlook Business](https://www.outlookbusiness.com/markets/bse-to-discontinue-stop-loss-market-orders-to-check-freak-trades). A stop is a limit order and may **not fill**. The simulator should allow that.
3. **Trading halts** at index moves of 10%, 15% and 20% [X] [NSE](https://www.nseindia.com/static/products-services/equity-market-circuit-breakers).
4. **Option prices can jump while the index stands still.** The Hindu reported that on 12 April 2024 at-the-money SENSEX puts went from about ₹116 to ₹750 within seconds [X] [report](https://www.pressreader.com/india/the-hindu-international-9BN2/20240507/282119231626441). On 10 September 2026 two expiring SENSEX calls were halted for 18 and 11 minutes [S] [Business Today](https://www.businesstoday.in/markets/stocks/story/some-bse-options-see-brief-trading-glitches-ahead-of-settlement-554556-2026-09-10). A simulator driven only by the index cannot show either. Say so on the page, or add a rare "price shock on one leg" event.

### How many paths?

For counts such as "5% of paths lose more than X", the error is √(p(1−p)/N): with 1,000 paths, 5% ± 0.7; with 10,000, ± 0.2.

For tail losses, the jump case above, 400 repeated draws from 200,000 paths [C]:

| Paths | 95% loss level | 95% average tail loss | 99% loss level | 99% average tail loss |
|---:|---:|---:|---:|---:|
| 500 | ±20% | ±16% | ±18% | ±16% |
| 1,000 | ±14% | ±11% | ±13% | ±11% |
| 2,000 | ±10% | ±8% | ±9% | ±8% |
| 5,000 | ±6% | ±5% | ±6% | ±5% |
| 10,000 | ±4% | ±4% | ±4% | ±4% |

(One standard error, as a share of the figure.) With fatter tails it is worse, above all for the average tail loss. In Yamai and Yoshiba's tests with 1,000 samples at 99%, normal losses gave a relative error of 0.05 for both measures; a fat-tailed law (stable, α = 1.5) gave 0.20 for the loss level and 5.91 for the average [S] [paper, 2002](https://www.imes.boj.or.jp/research/papers/english/me20-1-4.pdf).

**Suggestion:** 2,000 paths at once for the screen, 10,000 in the background for tail figures, and the error always printed. Beyond that the model's own error is larger than the sampling error [I], and more paths only make a wrong number look precise.

---

## 6. Showing the results well

**What the evidence says about misreading**

- People read a widening cone as the thing itself growing. In a hurricane study, 70% of viewers of the cone said the storm got larger, against 39% of those shown separate tracks. [S] [Padilla, Ruginski and Creem-Regehr, 2017](https://pmc.ncbi.nlm.nih.gov/articles/PMC5626802)
- Separate tracks have their own trap: people over-weight the line that passes through their point. A farther oil rig was judged worse hit in 304 of 688 trials when a track crossed it, against 12 of 688 when none did [S, same paper]. A trader will do this with a path that touches the strike.
- Dots each standing for an equal share of outcomes gave steadier estimates than smooth curves, by about 1.15 times [X] [Kay and others](https://vis.mit.edu/classes/6.859/readings/pdfs/Kay-WhenishIsMyBus.pdf).
- Letting people sample outcomes made them understand the chance of loss better, **and** invest more in the risky fund [X] [Kaufmann, Weber and Haisley, 2013](https://econpapers.repec.org/RePEc:inm:ormnsc:v:59:y:2013:i:2:p:323-340). A good simulator can raise confidence. Expect that in yourself.

**Views, in order of usefulness** [I, drawing on the above]

1. **Loss first.** "In 23 of 100 paths this loses; in 4 it loses more than ₹X (between 3 and 5)." Counts, not decimals.
2. **Heat map of profit by index and time**, from full repricing, with volatility as a switch. This is the professionals' grid; it needs no probability.
3. **Paths coloured by outcome**, 50 to 100 drawn at random with a "draw again" button, over a pale band. State how many are not shown. Clicking a path opens it in the replay view with its fills.
4. **First touch**: when the stop or target is hit, and which first. "Ends in profit" and "never hits the stop" are different numbers; show both.
5. **Time in loss and deepest loss** on paths that end in profit. This is what tests a trader's nerve.
6. **What the losing paths share**, below.
7. **How the answer moves** when the assumptions move: volatility response, spread, jump rate. If the ranking of two strategies flips, say so.

**Finding which conditions lead to losses.** The field is called scenario discovery. PRIM peels away the dullest slice of the data until a box full of losses remains; CART is an ordinary decision tree. Each box is judged by *coverage* (share of all losses it catches), *density* (share of its cases that are losses) and how simple it is. RAND's comparison: both work, both imperfectly; the first box was sound (density 81% and 77%), the second unreliable; boxes found on resampled data overlapped only about 35% to 40% [S] [paper, 2008](https://www.rand.org/content/dam/rand/pubs/working_papers/2008/RAND_WR557.pdf). So **show one rule, of two or three conditions, and test it on fresh paths before displaying it**. A shallow tree is enough to begin. Useful path features: largest fall and rise, when they came, fastest 5-minute move, realised volatility, volatility change, distance from the short strikes at 14:30.

**Reverse stress testing** starts from the loss and asks for the likeliest way to reach it. Glasserman, Kang and Kang estimate the average market move given a large loss, then scale it by how fat the tails are, and warn that relying on one scenario, even the likeliest, can mislead [S] [paper, 2013](https://www.financialresearch.gov/working-papers/files/OFRwp0007_GlassermanKangKang_StressScenarioSelectionbyEmpiricalLikelihood.pdf). Two simple versions [I]: on the grid, the smallest index move that reaches your loss limit at each hour and volatility; among the paths, the few that reach the limit with the least unusual moves.

---

## 7. Known failures and their lessons

| Case | What happened | Lesson for the tool |
|---|---|---|
| **LJM, 5 and 6 February 2018** | Short S&P options; over 80% lost, more than $1 billion. The CFTC alleged that the stated worst day (20% to 40%) was the fund's own past worst day, rounded and doubled, while its automatic historical scenarios showed far more and were not used; and that volatility risk was waved off as reverting to normal. [S] [complaint](https://cftc.gov/media/5936/enfljmfundscomplaint052721/download). The parallel SEC case ended on 30 June 2025 by consent, nothing admitted or denied [S] [release](https://www.sec.gov/enforcement-litigation/litigation-releases/lr-26338) | Never size the worst case from your own record. Show the bad scenario beside the order size, where it cannot be skipped |
| **The same day, the market** | VIX rose about 20 points as funds that had to buy volatility chased it; the S&P fell about 4%, and an inverse-volatility product lost 84% [S] [BIS](https://www.bis.org/publ/qtrpdf/r_qt1803t.htm) | A 4% fall can bring a volatility move far beyond any average rule. Give volatility its own shocks |
| **5 August 2024, VIX near 66** | Mostly quotes widening before the open, in little trading [S] BIS Bulletin 95 | Mid prices lie in thin markets. Value exits at the touch, not the mid |
| **India: 4 June and 5 August 2024** | NIFTY −5.93% with VIX +28%; then −2.7% with VIX +42% [S/X]. The smaller fall brought the larger relative volatility jump, because VIX started near 14, not 21 [C] | Volatility response depends on where it starts and why. One fixed slope is not enough |
| **Expiry-day conduct** | SEBI's interim orders alleged index manipulation on expiry days: Jane Street, July 2025 [X] [report](https://www.business-standard.com/amp/markets/news/sebi-bars-jane-street-orders-rs-4844-cr-disgorgement-market-manipulation-125070400081_1.html), and the SENSEX closing auction of 13 August 2026 [X] [report](https://www.businesstoday.in/markets/story/sebi-flags-prima-facie-manipulation-in-sensex-closing-auction-session-blocks-two-entities-550200-2026-08-19). Both are allegations; Jane Street disputes them | Expiry afternoons are not ordinary afternoons speeded up. Draw expiry-day paths from past expiry days |
| **OCC's own volatility model** | The clearing house reported that its earlier model could simulate near-zero volatility, gave a call and a put at the same strike different volatilities, and often produced prices open to arbitrage [S] [filing, 2022](https://govinfo.gov/content/pkg/FR-2022-02-11/pdf/2022-02913.pdf) | Move volatility in logarithms, never by adding percentages. Test every simulated chain for negative butterflies |
| **Scenario tables in general** | Haugh and co-authors (September 2026) built an S&P option portfolio that looked safe in every standard scenario and was not. They note such tables are rarely checked against what happened, and that some scenario happens every day, so they could be [S] [paper](https://arxiv.org/pdf/2609.37273) | Back-test the simulator itself. Report a range, not a single figure |

**The common thread** [I]: false comfort came from a volatility assumed calm, prices assumed tradable, a worst case taken from recent memory, or bad results that nobody had to look at.

---

## 8. Who does what

| | Grid of fixed shocks | Simulated scenarios | Full repricing | Volatility tied to index | Short expiries moved more | Trader's rules on paths | Checked against outcomes |
|---|---|---|---|---|---|---|---|
| Optiver (2014) | Yes | Risk capital only | Not stated | Not stated | Yes | n/a | Weighted vega was |
| US banks (Fed forms) | Yes | Separate models | Yes | Firm's choice | Not stated | n/a | By rule |
| NSE, SEBI | Yes, 16 | Stress fund only | Yes | Crossed, not linked | No | No | Not checked by me |
| CME SPAN 2 | Stress part | Yes, historical | Yes | Yes, SABR | Not stated | No | Yes |
| OCC STANS | Stress part | Yes, 10,000 | Yes | Yes | Yes, proposed Dec 2024 | No | Yes |
| Interactive Brokers | Yes | Not found | Yes | User sets | Yes | No | Not found |
| thinkorswim | Price slices | No | Yes | Sticky ratio | Per expiry, by hand | No | Not found |
| Sensibull | Sliders | No | Yes | No sign of it | No | No | Asked; none given |
| AlgoTest | Not found | Shuffled trades | Replayed prices | Replayed | n/a | On history only | Not found |
| OptionStratLib | No | Yes | Yes | Not documented | Term shocks exist | **Partly** | Not found |
| **Your tool, first version** | **Yes** | **Yes, historical** | **Yes** | **Yes, plus noise** | **Yes, measured** | **Yes** | **Yes, before launch** |

---

## 9. What I could not verify

- Any firm's present shock sizes, limits or volatility rule. Optiver's slides are from 2014.
- Eurex Prisma's scenario counts and how it moves volatility: the document is for members.
- Interactive Brokers, Deribit and the OCC website refused automated reading; those facts are from search extracts or regulators' filings.
- NSE's 35% weight and doubled range for its two extreme cases: search extract only.
- Whether SEBI's August 2026 draft Master Circular has been issued in final form.
- How Sensibull and Opstra compute probability of profit; how OptionNet Explorer and OptionVue move volatility.
- That *no* tool runs rules through simulated paths. I found none; a private or new one may exist.
- NIFTY and SENSEX option spreads in fast markets, and NIFTY's own volatility response by expiry. No public measurement found.
- The jump sizes in my own test are invented for illustration.

## 10. Questions for you

1. **What decision should it serve?** Enter or not, how large, which of two strategies, or when to leave? Each needs a different first screen. I would start with "how large".
2. **Probabilities at all?** My recommendation: show only grids, paths and losing conditions until the calibration check passes, then add counts.
3. **What loss limit** in rupees or percent should the reverse stress test aim at?
4. **How far back should paths come from?** Rescaled history needs crashes in it. From 2019 you have March 2020, but not 2008.
5. **Overnight holds:** should gaps be drawn from past overnight moves separately from the day's moves? I recommend yes.
6. **How long will you wait?** Two seconds for 2,000 paths, or a minute in the background for 10,000?
7. **Will anyone but you see it?** Simulated outcomes shown to clients may raise SEBI questions that I did not research.

---

## Sources, and what each gave

**Regulators and clearing houses**
- [SEBI, stress testing circular, 1 Oct 2024 (copy)](https://caalley.com/sebi24/1727788822669.pdf): five stress methods, volatility up 100%.
- [SEBI, draft Master Circular for Clearing Corporations, Aug 2026](https://www.sebi.gov.in/sebi_data/commondocs/aug-2026/Annexure_A__p.pdf): margin ranges, expiry-day margin.
- [SEBI circular, 15 Oct 2026](https://www.sebi.gov.in/sebi_data/attachdocs/oct-2026/1792079571420.pdf): settlement on the 30-minute average, new timings.
- NSE pages on [parameters](https://www.nseindia.com/static/products-services/equity-derivatives-span-risk-parameter-files) and [margins](https://www.nseindia.com/static/products-services/equity-derivatives-margins): the same figures from the exchange.
- [CME SPAN deck, 2019](https://www.cmegroup.com/clearing/files/span-methodology.pdf): the 16 cases and a worked example.
- [CME SPAN 2 filing, Oct 2024](https://cftc.gov/filings/orgrules/rules1002246599.pdf): historical simulation, 99.5%, SABR.
- [OCC STANS filing, 2020](https://www.sec.gov/files/rules/sro/occ/2020/34-90763.pdf): 10,000 scenarios, tail average, correlation reruns.
- [OCC S&P volatility model, 2022](https://govinfo.gov/content/pkg/FR-2022-02-11/pdf/2022-02913.pdf): a small recipe for moving a surface, and faults of the old one.
- [OCC short-dated options, Dec 2024](https://www.govinfo.gov/content/pkg/FR-2024-12-06/html/2024-28538.htm): one-week volatility moves about twice one-month.
- [OCC intraday charge, Apr 2025](https://www.govinfo.gov/content/pkg/FR-2025-04-09/html/2025-06041.htm): 20-minute recalculation; end-of-day margin misses same-day options.
- [Portfolio margin notice, 2005](https://www.govinfo.gov/content/pkg/FR-2005-07-21/html/E5-3870.htm): −8% to +6% in ten points.
- [Basel MAR40](https://www.bis.org/committees/bcbs/basel-framework/81335/chapter-no-footnotes.pdf): the matrix method.
- [Federal Reserve FR Y-14Q, 2020 edition](https://www.federalreserve.gov/reportforms/formsreview/FRY-14Q_Instructions.pdf): banks' grids and full revaluation.
- [Eurex stress scenarios](https://eurex.com/ec-en/services/risk-management/stress-testing/stress-scenarios-and-exposure-aggregation): percentage and volatility-multiple shocks.

**Firms**
- [Optiver risk talk, 2014](http://www.topquants.nl/wordpress/wp-content/uploads/2015/01/Van-Gulik-Risk-management-at-Optiver.pdf): the one direct look inside a market maker.
- [Coremont, 2020](https://www.coremont.com/wp-content/uploads/2022/05/Coremont-Equity-Implied-Volatility-Dynamics-September-2020.pdf): which volatility rule fits equity indices.
- [Talos, 2023](https://go.talos.com/rs/545-ATY-448/images/Talos_Risk%20Measurement%20of%20Digital%20Asset%20Options_Aug%202023.pdf): full repricing against delta, with surface scenarios.
- [Jain Global advert](https://huntukvisasponsors.com/job/equity-derivatives-risk-developer-m1jl0qzidl0s): near-real-time volatility risk at a hedge fund.

**Papers**
- [Haugh and others, Sep 2026](https://arxiv.org/pdf/2609.37273): why scenario tables mislead.
- [Glasserman, Kang and Kang, 2013](https://www.financialresearch.gov/working-papers/files/OFRwp0007_GlassermanKangKang_StressScenarioSelectionbyEmpiricalLikelihood.pdf): reverse stress testing.
- [Lempert, Bryant and Bankes, RAND, 2008](https://www.rand.org/content/dam/rand/pubs/working_papers/2008/RAND_WR557.pdf): PRIM against trees.
- [Yamai and Yoshiba, 2002](https://www.imes.boj.or.jp/research/papers/english/me20-1-4.pdf): sampling error of tail measures.
- [Gibson and Pritsker, 2000](https://www.federalreserve.gov/PUBS/feds/2000/200025/200025pap.pdf): pricing on a grid, and its errors.
- [Panova and others, 2022](https://arxiv.org/pdf/2204.13740): measured Black-Scholes speeds.
- [Lund thesis, 2026](https://lup.lub.lu.se/student-papers/record/9243223/file/9243249.pdf): Greeks against full repricing.
- [Carr and López de Prado, 2014](https://arxiv.org/pdf/1408.1159): trading rules on simulated paths.
- [Padilla and others, 2017](https://pmc.ncbi.nlm.nih.gov/articles/PMC5626802): how cones and tracks are misread.

**Events**
- [CFTC complaint against LJM, 2021](https://cftc.gov/media/5936/enfljmfundscomplaint052721/download), [press release](https://www.cftc.gov/PressRoom/PressReleases/8392-21), [SEC release, 2025](https://www.sec.gov/enforcement-litigation/litigation-releases/lr-26338): ignored scenarios.
- [BIS Bulletin 95](https://www.bis.org/publications/bulletin-95-anatomy-vix-spike-august-2024.pdf), [BIS on 5 Feb 2018](https://www.bis.org/publ/qtrpdf/r_qt1803t.htm): spreads and forced buying.
- [Business Today, 4 Jun 2024](https://www.businesstoday.in/markets/market-commentary/story/election-results-2024-india-vix-jumps-india-alliance-exceeds-expectations-432101-2024-06-04): India VIX.

**Tools and code**
- Manuals, vendor pages and forum threads linked in section 3; GitHub, PyPI and crates.io records of 25 December 2026 for section 4.

# The backtest engine: decisions

**What the operator has decided about how strategies are written, simulated and analysed.** The rules of keeping this file are [the platform's](../plans/decisions.md): only the operator decides; an agent records it the same day; a changed row takes the old row's place and the old one moves to "Replaced"; "build" marks a choice the build made that stands until the operator overrules it. Open questions are in [questions.md](questions.md).

Prefixes: **ENG** the engine, **SPEC** the strategy builder, **SIM** the simulator (fills, slippage, charges), **PY** Python strategies, **ANA** analytics, **VAL** validation and optimisation.

## 1. The engine

| id | decision | since | status |
| --- | --- | --- | --- |
| ENG-1 | **Strategies are not compiled into the engine.** The operator is building it for the team at the startup first, and for a wider, subscription audience later, so users write strategies in the app without a release. | the operator, 2026-10-29 | decided, not built: [architecture](../plans/next/architecture.md) |
| ENG-2 | **Two ways to write a strategy, one simulator:** the visual builder, which runs natively in Rust, and Python code strategies for anything more complex. Both run in the same simulator, so a builder strategy and its Python rewrite give the same fills. | the operator, 2026-10-29 | decided, not built: [strategy-spec](next/strategy-spec.md), [python-strategies](next/python-strategies.md) |
| ENG-3 | **The data mode is chosen per run:** per-second snapshots (detail a strategy needs within the minute) or OHLC candles (lighter to compute and read). | the operator, 2026-10-29 | decided, not built: [simulator](next/simulator.md) §2; OHLC waits on row 18 |
| ENG-4 | **A hybrid mode joins them** where both exist: signals on candles, stop-losses and targets watched every second. | build, 2026-10-29 | decided, not built: [simulator](next/simulator.md) §2 |
| ENG-5 | **A run over many days is a background job** that never updates the dashboard frame by frame. **A single-day replay** runs at 1x to 60x, and the dashboard is updated **at most three times a second** (lazy updates), so the browser never falls behind or crashes. | the operator, 2026-10-29 | decided, not built: [simulator](next/simulator.md) §7, [dashboard](../plans/next/dashboard.md) |
| ENG-6 | **The engine is the one Rust crate `ssp-core`,** linked into the server and built as a Python module, so the builder, the replay, Python strategies and the feed share one reader, one clock and one simulator. | build, 2026-10-29 | decided, not built: [architecture](../plans/next/architecture.md) §2 |
| ENG-7 | **Greeks and implied volatility are computed in Rust with the [`blackscholes`](https://crates.io/crates/blackscholes) crate** (0.24.0, MIT; checked 2026-10-29: `f32` inputs and Greeks, theta per day, a dividend-yield field `q`, and `calc_rational_iv`, Let's Be Rational, in `f64`). Index options are priced as Black-76 through it (the forward as `s`, `q = r`), the forward taken from put-call parity in the same frame, at the strike where |C − P| is smallest (Cboe's rule); the crate sits behind `ssp-core`'s `greeks` module, since its last release was in September 2023. | the operator, 2026-10-29 (Black-76 and the forward: build) | decided, not built: [simulator](next/simulator.md) §8 |

## 2. The strategy builder

| id | decision | since | status |
| --- | --- | --- | --- |
| SPEC-1 | **Legs are chosen on the option chain the way algo_engine allowed:** by strike rule (ATM ± n, ITM/OTM n), by premium (range, closest, at least, at most), by straddle width, by delta (closest, range), by exact strike, or by clicking a call or put on the chain panel of an index that has one. | the operator, 2026-10-29 | decided, not built: [strategy-spec](next/strategy-spec.md) §4 |
| SPEC-2 | **The builder goes past algo_engine and AlgoTest:** entry and exit timing; DTE, weekday, VIX and regime filters; simple and overall momentum entries; range breakouts; leg and overall stop-loss, target, trailing and lock-and-trail; every re-entry kind (immediate, at cost, momentum, reversed); lazy legs; and indicator conditions written as expressions. | build, 2026-10-29, accepted by the operator | decided, not built: [strategy-spec](next/strategy-spec.md) |
| SPEC-3 | **A strategy is a versioned document:** every edit makes a new version, and a run names the version it ran, so a result can always be traced to the exact rules that made it. | build, 2026-10-29 | decided, not built: [data model](../plans/next/data-model.md) |

## 3. The simulator

| id | decision | since | status |
| --- | --- | --- | --- |
| SIM-1 | **An order decided at second *t* fills at the touch of second *t + 1*:** a buy at the ask, a sell at the bid (was row 7). A run may choose another fill model; this is the one a new run starts with. | the operator, 2026-10-29 | decided, not built: [simulator](next/simulator.md) §4 |
| SIM-2 | **The difference between that fill and the decision second's price is reported as the strategy's slippage,** a cost line of its own beside charges, so a run shows what the spread and a second of latency cost it. The reference price is the decision second's LTP (row 23). | the operator, 2026-10-29 (the reference price: build) | decided, not built: [simulator](next/simulator.md) §5 |
| SIM-3 | **Every strategy has its own slippage field, a percentage of the premium bought or sold,** applied on top of the fill. It has no default; a run without it shows the extra slippage as unset (RULES.md rule 7). | the operator, 2026-10-29 | decided, not built: [simulator](next/simulator.md) §5 |
| SIM-4 | **Lot sizes and charges come from admin tables,** each row effective from a date: STT, exchange transaction charges, SEBI fee, stamp duty, GST and brokerage, per instrument kind. They are seeded from [the researched values](../plans/reference/indian-market-costs-and-contracts.md), each row marked unverified until the operator confirms it. | the operator, 2026-10-29 (was row 15) | decided, not built: [simulator](next/simulator.md) §6 |
| SIM-5 | **Money is integer paise end to end** in the simulator, the trade list and the stored results; rupees exist only at the edge. | build, 2026-10-29 | decided, not built |

## 4. Python strategies

| id | decision | since | status |
| --- | --- | --- | --- |
| PY-1 | **Python is used for code strategies and for analysis,** where Rust is weak at charts and statistical modelling. | the operator, 2026-10-29 | decided, not built: [python-strategies](next/python-strategies.md) |
| PY-2 | **Each Python run is its own process** in the `ssp-worker` container: no network, the data mounted read-only, CPU, memory and time caps. Opening it to users outside the team waits on row 22. | build, 2026-10-29 | decided, not built: [python-strategies](next/python-strategies.md) §5 |

## 5. Analytics

| id | decision | since | status |
| --- | --- | --- | --- |
| ANA-1 | **The analytics the operator named:** Sharpe, Sortino, the Kelly criterion, Monte Carlo simulation, walk-forward optimisation, bootstrapping, regime detection, statistical analysis with graphs, drawdowns (maximum, and their length in days), win ratio, average profit and loss, the largest profit and loss of each day and of the whole test, trades filtered by DTE 0 to 6, hypothesis testing, out-of-sample validation, volatility clustering, multiple testing, and whatever else modern strategy research requires. | the operator, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) |
| ANA-2 | **Every claim carries its evidence:** a metric is shown with its sample size, and a ratio with its confidence interval where one exists. | build, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) |
| ANA-3 | **Charts are drawn in the browser.** Rust computes the per-run metrics; the Python worker computes the heavy analyses and returns Plotly figure specifications that the dashboard draws. | build, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) |
| ANA-4 | **Rupees first, and ratios honest about their base:** P&L is reported in rupees; a ratio of returns uses the run's entered capital (row 20), never compounded; every ratio is computed over all session days with zeros on flat days and shows the share of days traded beside it, and the Sharpe ratio is also shown with Lo's autocorrelation correction. | build, 2026-10-29, from [the risk reference](reference/return-risk-and-regime-analytics.md) §1 | decided, not built: [analytics-plan](next/analytics-plan.md) §1 |
| ANA-5 | **Analyses never look ahead either** (rule 6): anything that labels a day used to select or filter (a regime, a volatility tercile, a forecast) comes from data before that day, with filtered (never smoothed) regime probabilities; hindsight analyses are labelled annotations only. | build, 2026-10-29, from [the risk reference](reference/return-risk-and-regime-analytics.md) §11 | decided, not built: [analytics-plan](next/analytics-plan.md) §6 |
| VAL-1 | **Every trial is recorded.** Each run of a parameter sweep, an optimisation or a manual re-run of a strategy family is kept with its return series, so the deflated Sharpe ratio and the probability of backtest overfitting count every attempt, not only the best. | build, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) §4 |
| VAL-2 | **Walk-forward and cross-validation are purged and embargoed:** a trade spanning a split is dropped from the in-sample and an embargo of at least the longest holding period follows; walk-forward (anchored or rolling), CSCV and CPCV are offered, the stitched out-of-sample curve being the walk-forward's result. | build, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) §4 |
| VAL-3 | **A hold-out can be locked and spent once:** the most recent part of a family's range, untouchable by any run until the user spends it on a final configuration; the spend is recorded and cannot be undone. | build, 2026-10-29 | decided, not built: [analytics-plan](next/analytics-plan.md) §4 |

## Replaced

None yet.

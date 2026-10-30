# The backtest engine

**What it is:** everything that turns a strategy and a range of days into fills, positions, P&L and evidence. It covers the visual strategy builder and its interpreter (the only way to write a strategy: no user writes code, ENG-2), the simulator (the clock, the view a strategy sees, orders, fills, slippage, charges, expiry), adjusting a finished result without running it again, and the analytics and validation that judge a result, the heavier of which the Python worker prepares on its own after every run. It reads market data only through [the market data library](../market_data/README.md) and places no order anywhere (RULES.md rule 1). The source mirrors it: the `spec`, `expr`, `view`, `clock`, `sim`, `costs`, `greeks`, `results`, `adjust`, `metrics`, `backtest` and `sweep` modules of `crates/ssp-core`, and the analytics package `python/ssp_worker`, which reads the stored results and never calls the engine ([architecture](../plans/next/architecture.md) §2).

**Its first rules are the platform's rules 5, 6 and 7:** unknown stays unknown, a backtest never looks ahead, and no default is invented for a charge, a lot size, a slippage or the risk-free rate. **Nothing in it runs while the market is open** (the platform's PRJ-6).

**Status (2026-10-30):** of the engine, A0 built only the analytics worker's package skeleton (`python/ssp_worker`, which logs its acceptance lines) and the admin tables of lot sizes and charges with their unverified seeds (SIM-4), recorded in [the platform's build log](../plans/build-log.md); A2 built the calendar's DTE in calendar days (ENG-9) and the market-hours answer the engine obeys (PRJ-6) in `ssp-core::calendar` ([build log](build-log.md) A2); its own modules in `ssp-core` start with A3. The decisions of 2026-10-29 are recorded, including the operator's second round of the same day: the builder only, no user Python; the entry at a time or within a range; the slippage percentage and an intraday strategy's filters (VIX among them) applied after the run; the repo rate entered by the admin; capital per run, margin later. The builder's document, the simulator, the analytics and the analytics worker are planned, and were corrected after two readiness reviews (the data mode on the run, the expression grammar and indicator formulas, exact charges, the metric keys, the regime definitions, the hold-out); the analytics plan rests on two researched references. Schema-1 index days are left out of runs meanwhile (row 28, the market data library's). On 2026-10-30 the plans took in the platform's PRJ-9 (the underlying from the catalogue, never an exchange; a run the catalogue cannot back refused before it starts) and a memory budget per run, met by holding each open day as shared columns ([build log](build-log.md) A2b); the engine's modules are the `engine` track's of [parallel-build](../plans/next/parallel-build.md), approved on 2026-10-30 (the platform's row 31).

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The engine's decisions: the engine (ENG), the strategy builder (SPEC), the simulator (SIM), Python analytics (PY), analytics (ANA), validation and optimisation (VAL). |
| [questions.md](questions.md) | No question is open; rows 20, 23, 24 and 26 were answered on 2026-10-29 (ANA-7, SIM-2, ENG-9, SIM-3). |
| [build-log.md](build-log.md) | What was built in the engine, newest last: A2, the calendar's DTE and the engine's plan corrections; A2b, the scope and a memory budget per run in the engine's plans. |

### next/: decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [strategy-spec.md](next/strategy-spec.md) | planned 2026-10-29; ENG-1 to ENG-3, SPEC-1 to SPEC-4, SIM-3, ANA-6; corrected 2026-10-30 for PRJ-9 | The visual builder's strategy document: its top level (no server fields, no data mode: both belong elsewhere), the evaluation order, parameters and grid or random sweeps, timing (an entry at a time or within a range) and filters (applied after the run for an intraday strategy), legs and every strike rule, leg and overall risk, re-entry and momentum, range breakouts, the expression language's tokens, grammar and types, every indicator's formula and warm-up, validation, two worked examples. |
| [strategy-spec-examples.md](next/strategy-spec-examples.md) | planned 2026-10-29; the spec's §10, PRJ-7 | Two complete documents (a NIFTY short straddle with stop-losses and re-entry at cost, the build's first proof; a NIFTY futures EMA crossover with an ATR stop) and how each evaluates second by second. |
| [simulator.md](next/simulator.md) | planned 2026-10-29; ENG-2 to ENG-9, SIM-1 to SIM-5, ANA-6, VAL-3, PRJ-6; corrected 2026-10-30 for PRJ-9, the memory budget per run and the run's entry point | The loop, the run's data modes, frame ordering, zero as no data, the calendar (schema-1 days, VIX's one source), the view and the look-ahead guard, orders and fills (one pending order per leg, no price before a decision), slippage (measured in the run, and the percentage applied after it), charges exact in nano-paise and rounded per day, brokerage plans, lot sizes, runs and replays and the market-hours rule, Greeks and IV with the admin's repo rate, positions and expiry settlement, the results and their adjustments, the tests. |
| [analytics-worker.md](next/analytics-worker.md) | planned 2026-10-29; PY-1, PY-2, ANA-6, PRJ-6; replaces the withdrawn Python-strategies plan | How the Python analyses run after every run, sweep, walk-forward and adjustment: what queues them, the view Rust writes for them, the supervisor and its limits, the market-hours rule, the outputs and failures, the tests. |
| [analytics-plan.md](next/analytics-plan.md) | planned 2026-10-29; ANA-1 to ANA-7, VAL-1 to VAL-3 | What is computed per run in Rust and after it in Python, the exact Sharpe, Sortino and annualisation, the per-day market table, every `metrics.json` key, adjusting a result without a rerun, sweeps and walk-forward, the trial registry and the hold-out, the rule regimes' definitions, the charts. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [validation-and-overfitting.md](reference/validation-and-overfitting.md) | Hypothesis tests on a strategy's returns, Sharpe-ratio inference (PSR, MinTRL, DSR), multiple testing, White's Reality Check and Hansen's SPA, the probability of backtest overfitting, walk-forward and purged cross-validation, block bootstraps, what the platform must record. Researched 2026-10-29. |
| [return-risk-and-regime-analytics.md](reference/return-risk-and-regime-analytics.md) | Return construction, performance and risk metrics, trade analytics, position sizing, distribution tests, volatility clustering, regime detection, options analytics and P&L attribution, benchmark-relative measures, the chart for each. Researched 2026-10-29. |

The cost and contract facts the simulator's admin tables are seeded from are the platform's: [indian-market-costs-and-contracts.md](../plans/reference/indian-market-costs-and-contracts.md).

`completed/` takes this group's plans once they are built; `reports/<date>/` takes what a backtest showed, never rewritten.

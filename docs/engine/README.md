# The backtest engine

**What it is:** everything that turns a strategy and a range of days into fills, positions, P&L and evidence. It covers the visual strategy builder and its interpreter, the simulator (the clock, the view a strategy sees, orders, fills, slippage, charges, expiry), Python code strategies, and the analytics and validation that judge a result. It reads market data only through [the market data library](../market_data/README.md) and places no order anywhere (RULES.md rule 1). The source mirrors it: the `spec`, `expr`, `view`, `clock`, `sim`, `costs`, `greeks`, `results`, `metrics` and `sweep` modules of `crates/ssp-core`, the `ssp` Python module in `crates/ssp-py`, and `python/ssp_sdk`, `python/ssp_worker` and `python/ssp_analytics` ([architecture](../plans/next/architecture.md) §2).

**Its first rules are the platform's rules 5, 6 and 7:** unknown stays unknown, a backtest never looks ahead, and no default is invented for a charge, a lot size or a slippage.

**Status (2026-10-29):** nothing built. The decisions of 2026-10-29 are recorded. The builder's document, the simulator and Python strategies are planned. The analytics plan rests on two researched references.

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The engine's decisions: the engine (ENG), the strategy builder (SPEC), the simulator (SIM), Python strategies (PY), analytics (ANA), validation and optimisation (VAL). |
| [questions.md](questions.md) | Rows 20, 23 and 24: the capital a return is measured on, the slippage report's reference price, and the clock time to expiry is measured on. |
| [build-log.md](build-log.md) | What was built in the engine, newest last. Empty until the first engine milestone. |

### next/: decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [strategy-spec.md](next/strategy-spec.md) | planned 2026-10-29; ENG-1, ENG-2, SPEC-1 to SPEC-3 | The visual builder's strategy document: its top level, timing and filters, legs and every strike rule, leg and overall risk, re-entry and momentum, range breakouts, the expression language and its indicators, validation, two worked examples. |
| [strategy-spec-examples.md](next/strategy-spec-examples.md) | planned 2026-10-29; the spec's §10 | Two complete documents (a NIFTY short straddle with stop-losses and re-entry at cost; a NIFTY futures EMA crossover with an ATR stop) and how each evaluates second by second. |
| [simulator.md](next/simulator.md) | planned 2026-10-29; ENG-3 to ENG-5, ENG-7, SIM-1 to SIM-5 | The loop, the data modes and the calendar, the view and the look-ahead guard, orders and fills, slippage, charges and lot sizes, runs and replays, Greeks and IV, positions and expiry settlement, the results, the tests. |
| [python-strategies.md](next/python-strategies.md) | planned 2026-10-29; ENG-2, PY-1, PY-2, row 22 | When to choose Python, the SDK and its type stubs, how the `ssp` module drives Python from Rust, the worker, the sandbox, code storage and the editor, parity with the builder. |
| [analytics-plan.md](next/analytics-plan.md) | planned 2026-10-29; ANA-1 to ANA-5, VAL-1 to VAL-3 | What is computed per run in Rust and on demand in Python, every metric and test, sweeps and walk-forward, the trial registry, the charts. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [validation-and-overfitting.md](reference/validation-and-overfitting.md) | Hypothesis tests on a strategy's returns, Sharpe-ratio inference (PSR, MinTRL, DSR), multiple testing, White's Reality Check and Hansen's SPA, the probability of backtest overfitting, walk-forward and purged cross-validation, block bootstraps, what the platform must record. Researched 2026-10-29. |
| [return-risk-and-regime-analytics.md](reference/return-risk-and-regime-analytics.md) | Return construction, performance and risk metrics, trade analytics, position sizing, distribution tests, volatility clustering, regime detection, options analytics and P&L attribution, benchmark-relative measures, the chart for each. Researched 2026-10-29. |

The cost and contract facts the simulator's admin tables are seeded from are the platform's: [indian-market-costs-and-contracts.md](../plans/reference/indian-market-costs-and-contracts.md).

`completed/` takes this group's plans once they are built; `reports/<date>/` takes what a backtest showed, never rewritten.

# The backtest engine

**What it is:** everything that turns a strategy and a range of days into fills, positions, P&L and evidence. It covers the visual strategy builder and its interpreter (the only way to write a strategy: no user writes code, ENG-2), the simulator (the clock, the view a strategy sees, orders, fills, slippage, charges, expiry), adjusting a finished result without running it again, and the analytics and validation that judge a result, the heavier of which the Python worker prepares on its own after every run. It reads market data only through [the market data library](../market_data/README.md) and places no order anywhere (RULES.md rule 1). The source mirrors it: the `spec`, `expr`, `view`, `clock`, `sim`, `costs`, `greeks`, `exposure`, `smile`, `span`, `margin`, `results`, `adjust`, `metrics`, `backtest` and `sweep` modules of `crates/ssp-core`, and the analytics package `python/ssp_worker`, which reads the stored results and never calls the engine ([architecture](../plans/next/architecture.md) §2).

**Its first rules are the platform's rules 5, 6 and 7:** unknown stays unknown, a backtest never looks ahead, and no default is invented for a charge, a lot size, a slippage or the risk-free rate. **It runs while the market is open, unless the admin's market-hours hold is on** (the platform's PRJ-6 as replaced on 2026-11-23, D8).

**Status (2026-11-05):** built but for what waits on tickvault's candle files. The builder and its interpreter are whole (B5); the simulator, its holds and expiry settlement, and the replay session (B4); the analytics worker (B6); and the analytics, sweeps, walk-forwards, the hold-out and ANA-11's four (B7). Each has its section in `docs/records/buildlog.json` (`tally buildlog render --group engine`). **C2, return on margin, is built** (2026-11-24, tasks 1 to 9 and its review's fixes): `ssp-core::span` and `margin`, the `margin` kind of the `market_read` job, the worker's `margin` analysis, its page and `ssp-app check span`, over NSE's files as the operator's script stores them ([the plan](next/span-margin-plan.md), [what was read and measured](reports/2026-11-24/c2-span-files.md)). Its evidence on `beonedge` and its gate are not made. Not built: `ohlc` and `hybrid` runs, `next_bar_open` and a strategy that reads `candles()` (C1, BAR-4), and what [analytics-plan](next/analytics-plan.md) §13 lists. Schema-1 index days stay out of runs (the market data library's SRC-7). Stage B's gate is the operator's ([the report](../reports/2026-11-05/stage-b-gate.md)).

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The engine's decisions: the engine (ENG), the strategy builder (SPEC), the simulator (SIM), Python analytics (PY), analytics (ANA), validation and optimisation (VAL). |
| [questions.md](questions.md) | Frozen at its import of 2026-11-04; rows 36 to 52 were answered since. Rows 53 to 57, on SPAN margin, were answered on 2026-11-05 (ANA-14 to ANA-18, [plan](next/span-margin-plan.md) §12); what the build met is Q-65 to Q-71 in `docs/records/questions.json`, each with what is done meanwhile. Rows 33 to 35 were answered on 2026-11-03 (SIM-6, SIM-7, SPEC-5); rows 20, 23, 24 and 26 were answered on 2026-10-29 (ANA-7, SIM-2, ENG-9, SIM-3). |
| [build-log.md](build-log.md) | Frozen at its import of 2026-11-04; B4, B5 and B7 are in `docs/records/buildlog.json`. What was built in the engine, newest last: A2, the calendar's DTE and the engine's plan corrections; A2b, the scope and a memory budget per run in the engine's plans; A4, the simulator and the views, minimal; A5, the builder, minimal. |

### next/: not wholly built

| document | status | what it is for |
| --- | --- | --- |
| [strategy-spec.md](next/strategy-spec.md) | built in B5 (`3a424f1` to `9340484`), but for a run that reads `candles()` (C1) | The visual builder's strategy document: its top level (no server fields, no data mode: both belong elsewhere), the evaluation order, parameters and grid or random sweeps, timing (an entry at a time or within a range) and filters (applied after the run for an intraday strategy), legs and every strike rule, leg and overall risk, re-entry and momentum, range breakouts, the expression language's tokens, grammar and types, every indicator's formula and warm-up, validation, two worked examples. |
| [strategy-spec-examples.md](next/strategy-spec-examples.md) | both built: example A in A5, example B in `8aaf201`; it is the spec's §10, and moves with it | Two complete documents (a NIFTY short straddle with stop-losses and re-entry at cost, the build's first proof; a NIFTY futures EMA crossover with an ATR stop) and how each evaluates second by second. |
| [simulator.md](next/simulator.md) | built in B4, but for `ohlc` and `hybrid` runs and `next_bar_open` (C1) | The clock, the view a strategy sees, orders, fills, slippage, charges, expiry, holds, the replay session and a run's determinism. |
| [analytics-plan.md](next/analytics-plan.md) | built in B7, but for its §13 | What is computed per run in Rust and after it in Python, the exact Sharpe, Sortino and annualisation, the per-day market table, every `metrics.json` key, adjusting a result without a rerun, sweeps and walk-forward, the trial registry and the hold-out, the rule regimes' definitions, the charts. |
| [span-margin-plan.md](next/span-margin-plan.md) | C2: tasks 1 to 9 built (2026-11-24); its evidence (task 10) and its gate are not | Return on the margin the positions blocked (ANA-7): the exchanges' daily SPAN and ELM files and their terms, `M_t`, the arithmetic for a hedged book, which file at which moment, a view's margin worked out when asked, the metrics, what is unknown, the tasks and the questions. |

### completed/: built

| document | status | what it is for |
| --- | --- | --- |
| [analytics-worker.md](completed/analytics/analytics-worker.md) | built in B6 and B7; budgets measured on `falcon` only | How the Python analyses run after every run, sweep, walk-forward and adjustment: what queues them, the view Rust writes for them, the supervisor and its limits, the market-hours rule, the outputs and failures, the tests. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [validation-and-overfitting.md](reference/validation-and-overfitting.md) | Hypothesis tests on a strategy's returns, Sharpe-ratio inference (PSR, MinTRL, DSR), multiple testing, White's Reality Check and Hansen's SPA, the probability of backtest overfitting, walk-forward and purged cross-validation, block bootstraps, what the platform must record. Researched 2026-10-29. |
| [return-risk-and-regime-analytics.md](reference/return-risk-and-regime-analytics.md) | Return construction, performance and risk metrics, trade analytics, position sizing, distribution tests, volatility clustering, regime detection, options analytics and P&L attribution, benchmark-relative measures, the chart for each. Researched 2026-10-29. |

The cost and contract facts the simulator's admin tables are seeded from are the platform's: [indian-market-costs-and-contracts.md](../plans/reference/indian-market-costs-and-contracts.md).

`reports/<date>/` takes what a backtest or a check on `beonedge` showed, never rewritten: [the chart levels' stream](reports/2026-11-30/d43-levels.md) (D43, 2026-11-30): the size of the replay's levels events and a seek's cost with recording on and off; [one book and Fibonacci exits](reports/2026-11-30/one-book-and-exits.md) (2026-11-30): one algorithm choosing the put or the call credit against random entry, and trailing exits on the ATM straddle's averages; [the IV score against the straddle rule](reports/2026-11-30/iv-coverage.md) (2026-11-30): how many of the straddle premium rule's spikes each IV setting catches, and what followed the ones it missed; [the spike score on the archive](reports/2026-11-29/spike-tests.md) (D38, 2026-11-29): the trades it takes, a random-entry null, the rise each threshold needs and ATM IV after a spike; [NSE's SPAN and ELM files, read](reports/2026-11-24/c2-span-files.md) (C2, 2026-11-24), what 338 of them hold, 42 books beside marginism's figures, and the days walked over them; [the analysis child's address space](reports/2026-11-22/d4-address-space.md) (D4, 2026-11-22), what reserved it and what the pins give, over the operator's 84-day NIFTY run.

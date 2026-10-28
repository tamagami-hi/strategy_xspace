# The StrategySpace plan

**Status: phase 0 built 2026-10-28; the plans completed 2026-10-29 (PRJ-5); the build is ordered in [build-order.md](next/build-order.md) and has not started.** This page is the map: what the platform is, which plan covers which part, and in what order it is built. The phases 1 to 7 proposed on 2026-10-28 are replaced by the build order's stages, because the operator's answers of 2026-10-29 changed the shape (multi-user, strategies written in the app, Python, the market data API, candles from tickvault).

## What is being built

A multi-user backtesting platform for strategies on the Indian market (PRJ-1, PRJ-4): the operator and a teammate now, a subscription product later. A user writes a strategy in a visual builder or in Python (ENG-1, ENG-2), runs it over tickvault's second-by-second sessions or, once tickvault provides them, the broker's candles (ENG-3, BAR-2), watches a day replayed at up to 60x (ENG-5), and studies the result with analytics that test whether it is real (ANA-1, VAL-1). A separate API serves the same market data to the operator's other applications (FEED-1). Nothing places an order (rule 1).

## The plans

| Part | Plan | Group |
| --- | --- | --- |
| services, crates, modules, storage, security, resources | [architecture.md](next/architecture.md) | platform |
| the order of the build, milestones and their evidence | [build-order.md](next/build-order.md) | platform |
| sign-in, roles, the admin, service tokens | [accounts-and-access.md](next/accounts-and-access.md) | platform |
| Postgres tables and the result files | [data-model.md](next/data-model.md) | platform |
| the dashboard's API and its event streams | [http-api.md](next/http-api.md) | platform |
| the dashboard's pages | [dashboard.md](next/dashboard.md) | platform |
| reading tickvault's archive | [tickvault-archive.md](../market_data/reference/tickvault-archive.md) | market data |
| the columnar replay store | [replay-store-plan.md](../market_data/next/replay-store-plan.md) | market data |
| security ids | [security-id-plan.md](../market_data/next/security-id-plan.md) | market data |
| broker candles | [candles-plan.md](../market_data/next/candles-plan.md) | market data |
| the market data API | [feed-api-plan.md](../market_data/next/feed-api-plan.md) | market data |
| the strategy builder | [strategy-spec.md](../engine/next/strategy-spec.md) | engine |
| the simulator: clock, fills, slippage, charges, Greeks | [simulator.md](../engine/next/simulator.md) | engine |
| Python strategies and the worker | [python-strategies.md](../engine/next/python-strategies.md) | engine |
| analytics, validation, optimisation | [analytics-plan.md](../engine/next/analytics-plan.md) | engine |

The references they rest on: [validation and overfitting](../engine/reference/validation-and-overfitting.md), [returns, risk, volatility and regimes](../engine/reference/return-risk-and-regime-analytics.md), [Indian market costs and contracts](reference/indian-market-costs-and-contracts.md), [the archive survey](../market_data/reports/2026-10-28/archive-survey.md).

## The order

**Phase 0** (built 2026-10-28): the rules, the documents, `release_manager/`, CI, the repository and the archive surveyed. Recorded in [build-log.md](build-log.md) P0 to P0b.

**The plans** (2026-10-29): the decisions of that day in the three groups, the research references, and the plans above. Recorded in [build-log.md](build-log.md) P0c.

**The build,** in [build-order.md](next/build-order.md):

- **Stage A, the thin slice:** a NIFTY short straddle, built in the builder, run from the dashboard over every archived NIFTY day, its trades and headline metrics on screen.
- **Stage B, widen every part:** the whole archive, the replay store, the full simulator and builder, Python strategies, the full analytics, the full dashboard and admin, the market data API.
- **Stage C, what waits on the operator:** candles and OHLC mode (row 18), today's data in the feed (row 19), return on margin (row 20), sharing and outside users (rows 21, 22), and the deploy, which only the operator runs (rule 2).

## Gates

Each milestone's evidence is reported in its group's build log; the operator closes a gate (rule 10). The gates that matter most: every archive file decodes and matches tickvault's own scan (A1, B1); the replay store meets its measured targets (B2); a builder strategy and its Python rewrite fill identically (B6); every statistic matches its reference implementation (B7).

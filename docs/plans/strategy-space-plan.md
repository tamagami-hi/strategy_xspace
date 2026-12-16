# The StrategySpace plan

**Status: phase 0 built 2026-10-28; the plans completed 2026-10-29 (PRJ-5); the build is ordered in [build-order.md](next/build-order.md) and has started: A0, the workspace and CI, was built on 2026-10-29 ([build-log.md](build-log.md) A0), A1, the archive reader for the index chain files, on 2026-10-30, and A2, the registry and the calendar for the index chains, the same day ([the market data library's build log](../market_data/build-log.md) A1 and A2).** This page is the map: what the platform is, which plan covers which part, and in what order it is built. The phases 1 to 7 proposed on 2026-10-28 are replaced by the build order's stages, because the operator's answers of 2026-10-29 changed the shape (multi-user, strategies written in the app, the market data API, candles from tickvault). Later answers the same day removed Python strategies (Python only analyses the results), held backtesting during market hours, made a finished result adjustable without a rerun, and added sharing, the admin's risk-free rate and today's session in the feed.

**Where it stands (2026-11-05):** Stage A passed its gate on 2026-10-31. Stage B is built, B1 to B10, and its gate is the operator's ([the report](../reports/2026-11-05/stage-b-gate.md)); Stage C waits on tickvault's candle files, the operator and the `.env`. No question is open (the next row is 53). Nothing is deployed.

## What is being built

A multi-user backtesting platform for strategies on the Indian market (PRJ-1, PRJ-4): the operator and a teammate now, a subscription product later. A user writes a strategy in a visual builder (ENG-1, ENG-2), runs it over tickvault's second-by-second sessions or, once tickvault provides them, the broker's candles (ENG-3, BAR-2), watches a day replayed at up to 60x (ENG-5), changes a finished result's slippage percentage and VIX rule without running it again (ANA-6), and studies it with analytics, prepared automatically after each run, that test whether it is real (ANA-1, PY-1, VAL-1). A user may share a result or give a copy of a strategy (ACC-5). Backtests run while the market is open, unless the admin holds them to the close (PRJ-6 as replaced on 2026-11-23, D8). A separate API serves finished archived market data to the operator's other applications (FEED-1, FEED-3, FEED-4); today's data comes from their broker APIs, never a capture folder here. Nothing places an order (rule 1).

## The plans

| Part | Plan | Group |
| --- | --- | --- |
| services, crates, modules, storage, security, resources | [architecture.md](next/architecture.md) | platform |
| the order of the build, milestones and their evidence | [build-order.md](next/build-order.md) | platform |
| sign-in, roles, the admin, service tokens | [accounts-and-access.md](../completed/accounts/accounts-and-access.md) | platform |
| Postgres tables and the result files | [data-model.md](next/data-model.md) | platform |
| the dashboard's API and its event streams | [http-api.md](next/http-api.md) | platform |
| the dashboard's pages | [dashboard.md](next/dashboard.md) | platform |
| reading tickvault's archive | [tickvault-archive.md](../market_data/reference/tickvault-archive.md) | market data |
| the columnar replay store | [replay-store-plan.md](../market_data/completed/replay-store/replay-store-plan.md) | market data |
| instrument keys (security ids until E9) | [instrument-keys-plan.md](../market_data/next/instrument-keys-plan.md); the old ids in [security-id-plan.md](../market_data/completed/security-id/security-id-plan.md) | market data |
| broker candles | [candles-plan.md](../market_data/next/candles-plan.md) | market data |
| the market data API | [feed-api-plan.md](../market_data/next/feed-api-plan.md) | market data |
| the strategy builder | [strategy-spec.md](../engine/next/strategy-spec.md) | engine |
| the simulator: clock, fills, slippage, charges, Greeks | [simulator.md](../engine/next/simulator.md) | engine |
| the Python analytics worker | [analytics-worker.md](../engine/completed/analytics/analytics-worker.md) | engine |
| analytics, validation, optimisation | [analytics-plan.md](../engine/next/analytics-plan.md) | engine |

The references they rest on: [validation and overfitting](../engine/reference/validation-and-overfitting.md), [returns, risk, volatility and regimes](../engine/reference/return-risk-and-regime-analytics.md), [Indian market costs and contracts](reference/indian-market-costs-and-contracts.md), [the archive survey](../market_data/reports/2026-10-28/archive-survey.md).

## The order

**Phase 0** (built 2026-10-28): the rules, the documents, `release_manager/`, CI, the repository and the archive surveyed. Recorded in [build-log.md](build-log.md) P0 to P0b.

**The plans** (2026-10-29): the decisions of that day in the three groups, the research references, and the plans above, revised for the operator's later answers the same day. Recorded in [build-log.md](build-log.md) from P0c.

**The build,** in [build-order.md](next/build-order.md):

- **Stage A, the thin slice:** a NIFTY short straddle, built in the builder, run from the dashboard over every archived NIFTY day, its trades and headline metrics on screen.
- **Stage B, widen every part:** the whole archive, the registry (retired in E9) and then the replay store, the full simulator and builder, the analytics worker, the full analytics, the full dashboard, admin and sharing, the market data API over finished archived days only.
- **Stage C, what waits on the operator:** candles and OHLC mode (once tickvault writes them, BAR-4), return on margin (ANA-7, later), and the deploy, which only the operator runs (rule 2).

## Gates

Each milestone's evidence is reported in its group's build log; the operator closes a gate (rule 10). The gates that matter most: every archive file decodes and matches tickvault's own scan (A1, B1); the replay store meets its measured targets (B2); a filter applied after an intraday run gives exactly what it gives inside the run (A5); the Stage A gate runs over every archived NIFTY day whose strike axis is trusted (row 28, A7); every statistic matches its reference implementation (B7).

# StrategySpace

**A backtesting platform for trading strategies on the Indian market: write a strategy in a visual builder, test it on second-by-second market data or on OHLC candles, and find out whether its edge is real.**

StrategySpace replays a full trading session of the Indian market one second at a time, then the next session and the one after, fast enough that a multi-day backtest never stalls. A strategy runs against the raw 1-second snapshots (index option chains with L1 quotes; stocks and futures with five-level depth) when it needs detail within the minute, or against the broker's OHLC candles of any timeframe when it does not. The results come with the analytics a strategy researcher needs before trusting a backtest: risk and drawdown statistics, breakdowns by days to expiry, Monte Carlo and bootstrap intervals, walk-forward and out-of-sample validation, and tests for overfitting and multiple testing. It is served at `strategyspace.beonedge.in`, behind Cloudflare Access, for a small team.

> **Status: planned, not built.** The rules, the decisions, the release pipeline and CI are in place, the data source has been surveyed and measured, and every part of the application is planned for a one-pass build. No application code exists yet. See the [plan](docs/plans/strategy-space-plan.md).

## Features

| | Planned capability |
| --- | --- |
| **A visual strategy builder** | Legs, strike rules, stop-losses, targets, trailing, re-entries, momentum, range breakouts and indicator conditions, with the entry at an exact time or within a time range, and the exit time. It runs natively in Rust; nobody writes code |
| **Pick legs from the chain** | Choose an option leg by ATM ± n, by premium, by straddle width, by delta, by exact strike, or by clicking it on the option chain |
| **Second-by-second or candles** | Per-second snapshots for detail within the minute, the broker's OHLC candles (1, 3, 5 minutes and more, downloaded by tickvault) for lighter runs, or both: signals on candles, stops checked every second |
| **Realistic fills** | An order decided at second *t* fills at the bid or ask of *t + 1*; the spread and the second's latency are reported as slippage, beside every Indian charge (STT, exchange, SEBI, stamp duty, GST, brokerage) and a per-strategy slippage percentage of the premium |
| **Replay** | Watch one day replayed at 1x to 60x with its chain, positions and P&L; long runs work in the background |
| **Analytics that test the result** | Sharpe, Sortino, Calmar, drawdown depth and length, win rate, per-day extremes, DTE 0–6 and weekday breakdowns; Monte Carlo, bootstrap, Kelly, regime and volatility-clustering analysis; walk-forward, out-of-sample validation, the deflated Sharpe ratio and the probability of backtest overfitting. The analyses and their charts are prepared in Python automatically after every run |
| **Adjust without rerunning** | Change a finished run's VIX threshold, DTE set, weekdays or slippage percentage and see the results at once, without running the test again; each setting tried is counted, so overfitting stays visible |
| **Our own security ids** | Every option, future, stock and index gets a stable id; strategies subscribe the way they would to a broker's feed |
| **A market data API** | A separate service hands the same data, up to a requested time, to other applications holding a Cloudflare service token, and serves and streams today's session while it is being captured |
| **Accounts and sharing** | Each user's strategies and results are their own; a result can be shared read-only and a strategy handed over as an editable copy. An admin manages users, storage, lot sizes, charges and the risk-free rate (the RBI repo rate, with a weekly reminder to update it), and can see everyone's work |
| **Safe by construction** | Read-only access to the market data, no look-ahead, no invented defaults, no broker credentials or order placement anywhere, and no backtesting while the market is open, so the server's capture is never disturbed |

## How it works

```
tickvault archive (*.bin.zst, read-only)        broker candles (from tickvault, when ready)
        │ decoded once per day, after the close           │
        ▼                                                 ▼
replay store (columnar by security id) ── registry ── candle reader
        │
        ▼
ssp-core (Rust): clock · view · Greeks · builder · simulator · charges · metrics
        │                                          │
  ssp-app (axum)  ── results (Parquet) ──►  ssp-worker (Python)
  dashboard, accounts,                      analytics and charts,
  builder runs, replay                      after every run
        │                                          │
        └──────────── ssp-postgres ────────────────┘

  ssp-feed (axum, ssp-core): the market data API for other applications,
  from the archive, the store, the candles, and tickvault's live files for today

                                   all behind Cloudflare Access → nginx → loopback
```

### The data

The market data is captured by **tickvault**, a separate application on the same server, which records the Indian market once a second and archives each day as zstd-compressed binary files:

| Source | What a frame holds | One day, compressed → raw |
| --- | --- | --- |
| Index option chains (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX) | spot, India VIX, ATM ± 50 strikes of the nearest expiry, 15 fields per side | 26 MB → 585 MB (NIFTY) |
| Index futures and spot | every index's spot and three futures, five-level depth | 8 MB → 191 MB |
| F&O stocks | about 200 stocks: spot and three futures, five-level depth | 213 MB → 5.8 GB |

Prices are stored as integer paise, so nothing is rounded. The archive held 502 files covering 68 trading days when it was surveyed (2026-07-23 to 2026-10-28), and it grows every session. During the session tickvault writes the day raw, and the market data API reads those files to serve and stream today. tickvault is being extended to download the broker's historical candles as well, one file per day; StrategySpace will read them for its OHLC mode once they exist.

### Why a replay store

Decompressing is fast (about 2 GB/s on one core), but a whole day's raw frames are large, and the server's data disks read at 100–190 MB/s, so caching raw days would make replays slower than decompressing from the archive. StrategySpace instead decodes each day once into a column store keyed by its own security ids: a strategy that needs NIFTY's spot and ten strikes reads only those columns. The reasoning and measurements are in the [replay store plan](docs/market_data/next/replay-store-plan.md) and the [archive survey](docs/market_data/reports/2026-10-28/archive-survey.md).

## Tech stack

| Layer | Choice |
| --- | --- |
| Engine, data reader, simulator, services | **Rust** (axum, tokio), Greeks with the `blackscholes` crate |
| Analytics and charts | **Python** 3.13, reading the engine's stored results (Parquet) after every run |
| Dashboard | **React**, Vite, TypeScript; lightweight-charts and Plotly |
| Database | **Postgres**, with results as Parquet files |
| Packaging and hosting | Docker Compose on a home server, behind **Cloudflare Tunnel** and **Cloudflare Access** |
| Releases | `release_manager/status.sh`: build, verify, ship and deploy, with automatic rollback |
| CI | GitHub Actions |

## Repository layout

```
docs/                  decisions, questions, plans, references, manuals and reports (indexed in docs/README.md)
  plans/               the platform: architecture, build order, accounts, data model, API, dashboard
  market_data/         the archive format, the replay store, security ids, candles, the market data API
  engine/              the strategy builder, the simulator, the analytics and their worker, and their research
  strategies/          one folder per strategy
  manual/              deployment and operations
release_manager/       the release pipeline (status.sh) and the deployed stack's files
config/env.example     every environment variable the services read
.github/workflows/     continuous integration
RULES.md               how work is done here
```

The Rust workspace (`crates/`), the Python packages (`python/`), the dashboard (`ui/`), `migrations/` and `tests/` arrive with the build, laid out in the [architecture](docs/plans/next/architecture.md).

## Getting started

There is nothing to build yet. What runs today:

```bash
# validate the deployment contract
./release_manager/status.sh --do validate

# check the server is ready for a first deploy (read-only, needs SSH access to the server)
./release_manager/status.sh --diagnose
```

Requirements: `bash`, `jq`, `git`, `ssh` and `rsync`; Docker, a Rust toolchain, Python with `uv`, and Node once there is code.

## Deployment

Releases are built locally into a versioned, checksummed bundle, shipped over SSH, and deployed on the server by its own script. The deploy is health-gated and rolls back to the previous release automatically if the health check fails. The services listen on loopback only and are reached through Cloudflare Tunnel and an nginx virtual host, with Cloudflare Access in front.

- the release pipeline: [release_manager/README.md](release_manager/README.md)
- the one-time server, tunnel and Access setup: [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md)

## Roadmap

| Stage | What it delivers | State |
| --- | --- | --- |
| 0 | Foundations: rules, decisions, release pipeline, CI, data survey | **done** |
| Plans | Every part planned and researched for a one-pass build | **done** |
| A | The thin slice: a NIFTY straddle built, run and analysed from the dashboard | next |
| B | Every part widened: the whole archive, the replay store, the full builder, the analytics and their worker, adjusting results, replay, admin, sharing, the market data API with today's stream | planned |
| C | Candles and OHLC mode once tickvault has written its files; the first deploy, run by the operator | planned |

Details are in the [build order](docs/plans/next/build-order.md).

## Documentation

- [docs/README.md](docs/README.md): every document, by group and status
- [docs/plans/strategy-space-plan.md](docs/plans/strategy-space-plan.md): the map of the plans
- the decisions: [platform](docs/plans/decisions.md), [market data](docs/market_data/decisions.md), [engine](docs/engine/decisions.md)
- what is still open: [platform](docs/plans/questions.md), [market data](docs/market_data/questions.md), [engine](docs/engine/questions.md)

## Contributing

Every rule for working on this repository (safety, testing, commits, documentation) is in **[RULES.md](RULES.md)**.

## License

No license has been granted. All rights reserved.

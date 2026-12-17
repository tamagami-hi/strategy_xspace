# StrategySpace

**A backtesting platform for trading strategies on the Indian market: write a strategy in a visual builder, test it on second-by-second market data or on OHLC candles, and find out whether its edge is real.**

StrategySpace replays a full trading session of the Indian market one second at a time, then the next session and the one after, fast enough that a multi-day backtest never stalls. A strategy runs against the raw 1-second snapshots (index option chains with L1 quotes; stocks and futures with five-level depth) when it needs detail within the minute, or against the broker's OHLC candles of any timeframe when it does not. The results come with the analytics a strategy researcher needs before trusting a backtest: risk and drawdown statistics, breakdowns by days to expiry, Monte Carlo and bootstrap intervals, walk-forward and out-of-sample validation, and tests for overfitting and multiple testing. It will be served at `strategyspace.beonedge.in`, behind Cloudflare Access, for a small team.

> **Status: Stage A built and through its gate (2026-10-31); Stage B built, B1 to B10, and through its gate (2026-11-05). First deployed to `beonedge` on 2026-11-22 (C3), released as v0.1.0.**
> - **A0** laid the workspace: the Rust crates, the database schema and its seeds, the worker's and the dashboard's scaffolds, the three images and CI.
> - **A1 and A2** read the archive's index option chains, decoding all 386 files on the server as tickvault's own scan does. They gave every index, India VIX and option a permanent id: all 390 index chain days registered, and the registry rebuilt the same from the archive. They added the calendar: days, expiries, days to expiry and market hours.
> - **A3 to A5** built the engine's thin slice: the clock, the view and Greeks; charges and fills at the next second's touch; a run's files and metrics; and the builder's first features.
> - **A6 and A7** built the service and the first dashboard: sign-in and sessions; the job queue, held during market hours; strategies, runs, results and adjustments; the admin's forms; and `ssp-app check run`.
> - **Stage A's gate:** on the server, example A ran over every NIFTY day from 2026-07-23 to 2026-10-30 in 36.6 s, peaking at 176.3 MiB.
> - **Stage B:** B1 and B3 read and register the stock and index F&O matrices; B2 is the replay store; B4 the full simulator, its holds, expiry settlement and the replay session; B5 the full builder, its expression language, every strike rule, risk rule and re-entry; B6 and B7 the Python worker and every analysis, sweeps, walk-forwards, the hold-out and the is-it-real figures; B8 the full dashboard; B9 the accounts and admin; B10 the market data API over archived days. Candles, OHLC runs and SPAN margin are Stage C's.
> - **Verification:** code `f1cace2` is verified by one whole sweep (2,612 Rust, 854 Python, 998 Vitest tests and 40 Playwright journeys, lines 96.59%, 98.11% and 98.67% covered). The last recorded green CI is `d0ff4a5`, older than this code: [the gate report](docs/reports/2026-11-05/stage-b-gate.md) has what remains.
>
> See the [plan](docs/plans/strategy-space-plan.md) and the [build order](docs/plans/next/build-order.md).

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
| **Instrument keys** | Every option, future, stock and index is named by its key, such as `OPT:NFO:NIFTY:2026-11-03:2420000:CE`, the same in every file, the API and the dashboard; strategies subscribe the way they would to a broker's feed |
| **A market data API** | A separate service hands the same data, up to a requested time, to other applications holding a Cloudflare service token, for every day the archive holds; today's data comes from the broker's API in those applications |
| **Accounts and sharing** | Each user's strategies and results are their own; a result can be shared read-only and a strategy handed over as an editable copy. An admin manages users, storage, lot sizes, charges and the risk-free rate (the RBI repo rate, with a weekly reminder to update it), and can see everyone's work |
| **Safe by construction** | Read-only access to the market data, no look-ahead, no invented defaults, no broker credentials or order placement anywhere, and every job inside the containers' caps, so the server's capture is never disturbed; backtests run through the market session, and the admin can hold them to the close (PRJ-6, D8) |

## How it works

```
tickvault archive (*.bin.zst, read-only)        broker candles (from tickvault, when ready)
        │ decoded once per day, after the close           │
        ▼                                                 ▼
replay store (columnar by key) ── scan records ── candle reader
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
  from the archive, the store and the candles: archived days only

                                   all behind Cloudflare Access → nginx → loopback
```

At the start and after each close, the `market_scan` job scans each new archived source-day and each new candle day's EQUITY file into a scan record in Postgres, and writes the per-day market table; the catalogue and the waits on a run read those records. An instrument is named by its key everywhere, and no process keeps a table of instruments ([instrument keys plan](docs/market_data/next/instrument-keys-plan.md)).

### The data

The market data is captured by **tickvault**, a separate application on the same server, which records the Indian market once a second and archives each day as zstd-compressed binary files:

| Source | What a frame holds | One day, compressed → raw |
| --- | --- | --- |
| Index option chains (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX) | spot, India VIX, ATM ± 50 strikes of the nearest expiry, 15 fields per side | 26 MB → 585 MB (NIFTY) |
| Index futures and spot | every index's spot and three futures, five-level depth | 8 MB → 191 MB |
| F&O stocks | 223 stocks when B3 registered them (2026-10-31): spot and three futures, five-level depth | 213 MB → 5.8 GB |

Prices are stored as integer paise, so nothing is rounded. The archive held 502 files covering 68 trading days when it was surveyed (2026-07-23 to 2026-10-28), and it grows every session. StrategySpace reads only what tickvault has saved: a day exists for it once its file is in the archive, and it never reads tickvault's live files. tickvault is being extended to download the broker's historical candles as well, one file per day; StrategySpace will read them for its OHLC mode once they exist.

### Why a replay store

Decompressing is fast (about 2 GB/s on one core), but a whole day's raw frames are large, and the server's data disks read at 100–190 MB/s, so caching raw days would make replays slower than decompressing from the archive. StrategySpace instead decodes each day once into a column store keyed by each instrument's key: a strategy that needs NIFTY's spot and ten strikes reads only those columns. The reasoning and measurements are in the [replay store plan](docs/market_data/completed/replay-store/replay-store-plan.md) and the [archive survey](docs/market_data/reports/2026-10-28/archive-survey.md).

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
Cargo.toml             the Rust workspace (edition 2024); rust-toolchain.toml pins Rust 1.98
crates/
  ssp-core/            the engine, a library, so far: archive (tickvault's index chain and matrix files), instrument (the
                       instrument keys), scan (the archive and candle scans), calendar (days, expiries, DTE, market hours), exchange (the exchange classifier),
                       tables (the admin tables' rows), catalogue (what can be backtested), clock, view and greeks (a
                       run's multi-source days, guarded matrix views, derived bars, warm-up and replay clock controls,
                       IV and Greeks), spec (the strategy document),
                       backtest (a run's one entry point), sim (fills), costs (charges), results (a run's files),
                       metrics, adjust (a finished run seen through a view) and access (the Access JWT check)
  ssp-app/             the dashboard's service (accounts, jobs, runs, results, admin) and the headless check runners:
                       library ssp_app and binary ssp-app
  ssp-feed/            the market data API: library ssp_feed and binary ssp-feed
python/                the analytics worker, ssp_worker: its supervisor, child and analyses (uv, uv.lock)
ui/                    the dashboard: React, Vite, TypeScript (.nvmrc: Node 24)
migrations/            the Postgres schema and its seeds, embedded in ssp-app
docker/                app.Dockerfile, feed.Dockerfile, worker.Dockerfile, each running as uid 10001
tests/                 unit/<crate>/ (included by #[path]), integration/<crate>/, python/, and fixtures/ (archive days written
                       by tickvault's own codec, tests/fixtures/generate.py, SENSEX's in sensex/, the stock and index F&O
                       matrices in matrix/, matrix_broken/ and matrix_names/; the fixtures' keys and scan records
                       in keys/; greeks/, a Black-76 reference); the dashboard's are in ui/tests/
docs/                  decisions, questions, plans, references, manuals and reports (indexed in docs/README.md)
  plans/               the platform: architecture, build order, accounts, data model, API, dashboard
  market_data/         the archive format, the replay store, instrument keys, candles, the market data API
  engine/              the strategy builder, the simulator, the analytics and their worker, and their research
  strategies/          one folder per strategy
  manual/              deployment and operations
release_manager/       the release pipeline (status.sh) and the deployed stack's files
config/env.example     every environment variable the services read
.github/workflows/     continuous integration
RULES.md               how work is done here
```

The [architecture](docs/plans/next/architecture.md) §2 describes each part.

## Getting started

Requirements: `bash`, `jq`, `git`, `ssh` and `rsync`; Docker with Compose; Rust through `rustup` (it reads `rust-toolchain.toml`) and `cargo-llvm-cov`; Node 24 with npm; `uv` 0.10 with Python 3.13.

The integration tests and the end-to-end run need a Postgres. A throwaway one, with test-only credentials and its data in memory:

```bash
docker run -d --name ssp-test-postgres -e POSTGRES_USER=ssp_test -e POSTGRES_PASSWORD=ssp_test \
  -e POSTGRES_DB=strategy_space -p 127.0.0.1:54329:5432 --tmpfs /var/lib/postgresql/data postgres:17-alpine \
  -c max_connections=300
export SSP_TEST_DATABASE_URL=postgres://ssp_test:ssp_test@127.0.0.1:54329/postgres         # each test, and each end-to-end run, makes its own database
export SSP_DATABASE_URL=postgres://ssp_test:ssp_test@127.0.0.1:54329/strategy_space        # the app, locally
```

`cargo test` fails, naming this section, when `SSP_TEST_DATABASE_URL` is unset, and so do the worker's database tests in `pytest`. Remove the container with `docker rm -f ssp-test-postgres`. Postgres' default of 100 connections is too few when the Rust, Python and dashboard checks run side by side and the end-to-end journeys run as 6 shards (about 20 connections each), hence `max_connections=300`.

```bash
# CI's checks side by side, with a Postgres of their own (--e2e adds the journeys as shards;
# --serial, --shards, --images, --plain, --help;
# docs/manual/containers-and-deployment.md, "Continuous integration")
tools/ci/local.sh

# the verification sweep (RULES.md, "Verification")
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
(cd python && uv run ruff check && uv run pytest ../tests/python)
(cd ui && npm ci && npm run typecheck && npm test && npm run build)
./release_manager/status.sh --do validate

# coverage, each at least 80%
cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only
(cd python && uv run pytest ../tests/python --cov=ssp_worker)
(cd ui && npm run coverage)

# the app and its dashboard on http://127.0.0.1:47450 (build the dashboard first: cd ui && npm run build);
# without Cloudflare Access (allowed on a loopback address only) every request comes as SSP_DEV_ACCESS_EMAIL,
# and the first start seeds the admin from SSP_ADMIN_USERNAME and SSP_ADMIN_PASSWORD, so sign in as that admin
SSP_HOME=$PWD SSP_HTTP_ADDR=127.0.0.1:47450 SSP_ARCHIVE_DIR=$PWD/tests/fixtures/archive \
  SSP_APP_DATA_DIR=$PWD/target/dev-data SSP_REQUIRE_ACCESS=false SSP_DEV_ACCESS_EMAIL=you@example.com \
  SSP_ADMIN_USERNAME=admin SSP_ADMIN_PASSWORD='a local password of 12 or more' \
  cargo run -p ssp-app

# reset the admin's password (typed twice at the prompt, never an argument)
cargo run -q -p ssp-app -- admin reset-password
(cd ui && npm run dev)     # the dashboard's dev server, proxying /api and /health to 47450

# decode every index chain file of an archive and report each day as JSON (exit 0: nothing refused whole)
cargo run -q -p ssp-app -- check decode --archive tests/fixtures/archive

# scan every source-day of an archive, chains and matrices, as the market_scan job does, and report it as one JSON line
cargo run -q -p ssp-app -- check scan --archive tests/fixtures/archive

# run a builder document headless over an archive, with the admin rows from a file (the manual's psql dump)
cargo run -q -p ssp-app -- check run --archive tests/fixtures/examples --admin admin-rows.json \
  --strategy example-a.json --from 2026-10-19 --to 2026-10-28 --out "$(mktemp -d)" [--adjustment settings.json]

# rewrite the archive fixtures with tickvault's own codec (needs tickvault's repository); its output must not change
uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
  python tests/fixtures/generate.py --tickvault ~/PROJECTS/market_data_dwndr

# the end-to-end run: Playwright starts target/debug/ssp-app itself, over tests/fixtures/examples and a database and data folder
# of its own (ui/tests/e2e/serve.sh), both removed when it stops; 127.0.0.1:47450 must be free
cargo build --locked -p ssp-app && (cd ui && npm run build && npx playwright install chromium && npm run e2e)

# build an image (likewise feed and worker); CI's images job then starts it unconfigured and
# checks its two log lines, that it stays up, and uid and gid 10001
docker build -f docker/app.Dockerfile -t ssp-app:ci .

# check the server is ready for a first deploy (read-only, needs SSH access to the server)
./release_manager/status.sh --diagnose
```

## Deployment

Releases are built locally into a versioned, checksummed bundle, shipped over SSH, and deployed on the server by its own script. The deploy is health-gated and rolls back to the previous release automatically if the health check fails. The services listen on loopback only and are reached through Cloudflare Tunnel and an nginx virtual host, with Cloudflare Access in front.

- the release pipeline: [release_manager/README.md](release_manager/README.md)
- the one-time server, tunnel and Access setup: [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md)

## Roadmap

| Stage | What it delivers | State |
| --- | --- | --- |
| 0 | Foundations: rules, decisions, release pipeline, CI, data survey | **done** |
| Plans | Every part planned and researched for a one-pass build | **done** |
| A | The thin slice: a NIFTY straddle built, run and analysed from the dashboard | **done** (A0 to A7; its gate 2026-10-31) |
| B | Every part widened: the whole archive, the replay store, the full builder, the analytics and their worker, adjusting results, replay, admin, sharing, the market data API over archived days | built (B1 to B10); through its [gate](docs/reports/2026-11-05/stage-b-gate.md), 2026-11-05 |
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

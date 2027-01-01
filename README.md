# StrategySpace

[![Rust 1.98](https://img.shields.io/badge/Rust-1.98-CE422B?logo=rust&logoColor=white)](rust-toolchain.toml)
[![Python 3.13](https://img.shields.io/badge/Python-3.13-3776AB?logo=python&logoColor=white)](python/pyproject.toml)
[![TypeScript 7.0](https://img.shields.io/badge/TypeScript-7.0-3178C6?logo=typescript&logoColor=white)](ui/package.json)
[![React 19](https://img.shields.io/badge/React-19-087EA4?logo=react&logoColor=white)](ui/package.json)
[![PostgreSQL 17](https://img.shields.io/badge/PostgreSQL-17-4169E1?logo=postgresql&logoColor=white)](migrations/)
[![Docker Compose](https://img.shields.io/badge/Docker-Compose-2496ED?logo=docker&logoColor=white)](docker/)
[![Cloudflare Access](https://img.shields.io/badge/Cloudflare-Access-F38020?logo=cloudflare&logoColor=white)](docs/manual/containers-and-deployment.md)
[![Coverage gate 80%](https://img.shields.io/badge/coverage%20gate-80%25-2EA44F)](tools/ci/local.sh)
[![Status: in production](https://img.shields.io/badge/status-in%20production-2EA44F)](#deployment)
[![License: all rights reserved](https://img.shields.io/badge/license-all%20rights%20reserved-lightgrey)](#license)

StrategySpace is a Rust backtester for Indian options and futures. Build a strategy visually, replay it against one-second market snapshots or historical candles, then inspect the fills, costs and drawdowns behind the result.

**What it answers:** when one candle touches both the stop and the target, which came first? The same four prices fit two different paths, so every candle run names the path it assumed. [See the example](#which-price-came-first).

It has been in production for a small team since November 2026, on the team's own server behind Cloudflare Access. It simulates orders against recorded data and never sends an order to a broker.

[Build a first strategy](docs/manual/getting-started.md) · [Explore the simulator](docs/manual/simulator.md) · [Compare parameter sets](docs/manual/sweeps.md) · [Run a focused test](#getting-started)

## Which price came first?

Suppose a long option position has a stop at ₹95 and a target at ₹108. The next one-minute candle opens at ₹100, trades as high as ₹110 and as low as ₹90, then closes at ₹102.

| Possible path through the same candle | First threshold reached |
| --- | --- |
| ₹100 → ₹110 → ₹90 → ₹102 | Target at ₹108 |
| ₹100 → ₹90 → ₹110 → ₹102 | Stop at ₹95 |

Both paths produce the same open, high, low and close. The candle alone cannot tell you which exit came first. And reaching a threshold does not guarantee a fill at that price.

StrategySpace makes that assumption explicit in its [candle path model](crates/ssp-core/src/candles/path.rs). Each minute is walked as four frames (open, two extremes, close), and every candle run names the order of the extremes:

| Path | How each minute is read |
| --- | --- |
| `adverse` | Each leg meets the extreme that hurts it first: a sold leg its high, a bought leg its low. Legs held together share one spot order, the one worse for the position as a whole. A minute that touched both the stop and the target counts as the stop. |
| `low_first` | The underlying's low comes before its high every minute, and each option follows it by its side. |
| `high_first` | The underlying's high comes first, and each option follows it by its side. |

No path reads a minute's close before the minute has ended. On candles an order fills at the next bar's open, or at the frame where its stop or target triggered, moved against the trader by a fixed slippage. When one-second snapshots are available, you can replay the session at finer resolution and compare the trades: there an order decided at second *t* fills at the bid or ask of a later second (*t* + 1 by default), and the spread and delay are reported as slippage. Events between snapshots remain unobserved.

## From strategy to report

1. **Define the trade.** Choose an underlying, select strikes on its nearest expiry by rules such as premium or delta, and set entry conditions, stops, targets and re-entry rules. The [builder](docs/manual/strategies.md) saves a version of the strategy for the run.
2. **Replay the session.** The Rust engine advances the market clock and evaluates the strategy against the data visible at that point. The [fill model](crates/ssp-core/src/sim/fill.rs) distinguishes bid/ask execution with a delay, last-traded prices and candle-based fills.
3. **Inspect the result.** Follow the orders and fills, review [transaction charges](crates/ssp-core/src/costs/) and compare net returns across weekdays and days to expiry. [Replay a day](docs/manual/getting-started.md#watching-a-day-the-replay) of the run to watch it trade, or step through a session by hand in the [option simulator](docs/manual/simulator.md).
4. **Challenge the result.** Compare parameter sets, examine drawdowns and use [walk-forward analysis](python/ssp_worker/analyses/walk_forward.py) to see how choices made on one period perform on later data. Lock a [hold-out](docs/manual/sweeps.md#the-hold-out) before searching, and spend it once at the end.

## What it does

| Area | What it covers |
| --- | --- |
| **Strategy builder** | Option, future and equity legs; intraday, BTST and positional holds. Strikes by ATM ± n, premium range, closest premium, straddle width, closest delta, delta range, exact strike or a click on the option chain. Stops and targets in points, percent, premium, delta, the underlying or an expression; trailing, lock-and-trail, re-entry, momentum and one-at-a-time entries; an overall MTM stop and target. Conditions in an [expression language](docs/manual/expressions.md) with indicators, VWAP and spike detection. |
| **Two kinds of data** | One-second snapshots for detail within the minute, FYERS candles at 1 to 60 minutes for long history, or a hybrid run that takes seconds where the archive holds them and candles elsewhere. |
| **Fills and costs** | Fills at the next second's touch with a chosen delay, at the same touch or at the last traded price; on candles at the next bar's open under a chosen path. A slippage percentage of the premium on top. Every Indian charge (STT, exchange, SEBI, stamp duty, IPFT, GST) and the brokerage plan you choose, from dated admin tables. The SPAN margin a run's positions would have blocked, from the exchange's published parameters. |
| **Days to expiry** | Calendar DTE, or session DTE counted over trading days with the exchange holiday list. |
| **Results** | Six tabs in plain words: Summary, Trades, When it works, Risk and confidence, Costs and margin, and All figures. Net P&L, win rate, profit factor, drawdown, Sharpe, expectancy and charges; the equity curve with its fills; breakdowns by weekday, DTE, month and regime; how much of the profit came from the underlying's move, from volatility and from time. A number that cannot be known says why, rather than showing a guess. |
| **Adjust without rerunning** | Change a finished run's DTE set, weekdays, VIX range, regimes, excluded dates or slippage and see the result at once. Each setting tried is counted as a trial, so the search stays visible. |
| **Is the edge real?** | Parameter sweeps run in parallel, walk-forward windows, a locked hold-out, the deflated Sharpe ratio, the probability of backtest overfitting (CSCV and CPCV), bootstrap and Monte Carlo intervals, worked out by the engine and the [Python worker](python/ssp_worker/) after every run. |
| **Replay and simulator** | Watch a day of a run replayed at 1x to 60x with its chain, positions, levels and P&L, or place legs by hand on a recorded day and watch the book's payoff, Greeks and margin. |
| **Accounts and sharing** | Each user's strategies and results are their own; a result is shared read-only and a strategy handed over as a copy. The admin keeps users, lot sizes (from Dhan's and NSE's files), charges, brokerage plans, holidays, event days, splits, bonuses, rights issues and demergers, and the RBI repo rate. |
| **Feed API** | A [separate service](docs/manual/feed-api.md) serves finished days, the archived seconds and the one-minute candles, to other applications in JSON, CSV or Arrow. |
| **Ask Claude** | An [MCP server](docs/manual/claude.md) lets Claude read your strategies, runs, sweeps and market data and answer questions about them. It sees what you see, and it only reads. |
| **What if** (being built, in no release yet) | Takes one minute of a past or the running day and draws 2,000 ways the index could go from there to the close, each following one real past day, with the prices of its options on every one. It [shows what an option would be worth](docs/manual/what-if.md) if the day went like that; it does not say which way comes. |

## Market data

| Source | What it holds | Used for |
| --- | --- | --- |
| **tickvault archive**, one-second snapshots ([capture project](https://github.com/tamagami-hi/market_data_dwndr)) | Since 1 September 2026, index option chains (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX, BANKEX): spot, India VIX and ATM ± 50 strikes of the nearest expiry with bid and ask. Since 23 July 2026, index futures and F&O stocks with five-level depth. | Per-second runs, replays and the Feed API |
| **One-minute candles**, FYERS' history to the end of 2026, carried on from January 2027 by the capture project's [nightly Dhan job](https://github.com/tamagami-hi/market_data_dwndr#one-minute-candles-of-the-whole-market) | Index spots and India VIX, index and stock options and futures, NSE cash stocks | Candle runs at 1 to 60 minutes: stocks from 2018, NIFTY's weekly expiries from February 2019 |

Prices are integer paise, so nothing is rounded. A missing price stays unknown: it is never carried forward or repaired. The one exception is named on the result: an exit whose contract never trades again that day takes its last traded price. The archive is read-only, and a day exists for StrategySpace once its file is there.

A stock's old candles are adjusted for later splits while the strikes its options were written on are not. Around each split, bonus, rights issue or demerger the admin has confirmed, a run puts the share price back on the scale its options traded at.

## Architecture

```mermaid
flowchart TD
    A["TickVault snapshots"] --> B["Columnar replay store"]
    B --> C["Rust simulation engine"]
    D["One-minute candles"] --> C
    E["React strategy builder"] --> F["Axum application"]
    F -->|Run request| C
    F <--> G["PostgreSQL jobs and metadata"]
    C --> H["Parquet results"]
    H --> I["Python analytics worker"]
    I --> J["Reports and charts"]
    B --> K["Feed API"]
    D --> K
```

The [replay store](crates/ssp-core/src/store/) trades extra preparation and disk space for smaller reads on repeated runs. A strategy can read the instruments it needs without decoding the entire option chain for every trial.

Rust writes [run results](crates/ssp-core/src/results/) to Parquet. The [Python worker](python/ssp_worker/) reads those files separately, so statistical analysis stays outside the simulation loop. For a finished run, [adjustments](crates/ssp-core/src/adjust/) such as weekday filters can reuse the recorded trades. Changing an entry rule requires a new simulation.

**Built to be trusted:**

- **No look-ahead.** A decision at second *t* reads only what was visible at *t*; a candle's close becomes visible when its minute ends.
- **No invented defaults.** A run that needs a lot size, charge rate or session the admin tables lack is refused, naming the missing row. Dates before the first lot size or charge ever entered use that first one, and the run says so.
- **No orders.** There is no order placement anywhere in the code. What connects to a broker reads prices and nothing else: the candle downloader, and What if on the running day.
- **Bounded jobs.** Every run and analysis works inside its container's CPU and memory caps, so the server's live data capture is never disturbed.

## Languages and frameworks

### Languages

Non-blank lines of every file in the repository, counted on 2027-01-01 (after version 1.12.0, with What if as far as it is built). More than half of the code is tests.

| Language | Share | Code | Tests | Where it is used |
| --- | ---: | ---: | ---: | --- |
| **Rust** 1.98, edition 2024 | 66.2% | 173,689 | 221,805 | The engine (`ssp-core`), the application service (`ssp-app`) and the Feed API (`ssp-feed`) |
| **TypeScript** 7.0 | 20.5% | 56,406 | 65,974 | The dashboard (`ui/`), its unit tests and its Playwright journeys |
| **Python** 3.13 | 9.4% | 22,045 | 34,366 | The analytics worker, the FYERS downloader, the test-stack driver and the fixture generators |
| **CSS** | 1.6% | 9,375 | 0 | The dashboard's styles, in its dark and light themes |
| **Shell** (Bash) | 1.2% | 5,258 | 2,174 | The release pipeline and local CI |
| **JavaScript** (Node 24) | 0.8% | 2,671 | 1,963 | The SPAN-file and RBI repo-rate fetchers, and one-off study scripts in `docs/` |
| **SQL** | 0.2% | 1,065 | 92 | The PostgreSQL migrations |
| **HTML** | 0.1% | 831 | 0 | The dashboard shell and saved report pages |

### Frameworks and libraries

Versions are the ones locked in `Cargo.lock`, `python/uv.lock` and `ui/package-lock.json`.

| Part | Built with |
| --- | --- |
| **Engine and services** (Rust) | [axum](https://github.com/tokio-rs/axum) 0.8 and tower-http on [tokio](https://tokio.rs) 1.54; [sqlx](https://github.com/launchbadge/sqlx) 0.9 for PostgreSQL and migrations; [Apache Arrow and Parquet](https://github.com/apache/arrow-rs) 60 for results; zstd and lz4 for the archive and the replay store; scoped threads for parallel sweeps; [blackscholes](https://crates.io/crates/blackscholes) 0.24 for its IV solver; argon2 for passwords and jsonwebtoken for the Cloudflare Access check; [rmcp](https://github.com/modelcontextprotocol/rust-sdk) 3.17 for the MCP server and tokio-tungstenite for the live prices; tracing for logs; [mimalloc](https://github.com/purpleKarrot/mimalloc-rs) as the app image's allocator |
| **Analytics worker** (Python) | [NumPy](https://numpy.org) 2.5, [Polars](https://pola.rs) 2.1, [PyArrow](https://arrow.apache.org/docs/python/) 26, [SciPy](https://scipy.org) 1.18, [statsmodels](https://www.statsmodels.org) 0.15 and [arch](https://github.com/bashtage/arch) 8.0 for the statistics; [Plotly](https://plotly.com/python/) 7.1 for charts; psycopg 3.3 for the job queue; managed with [uv](https://github.com/astral-sh/uv) |
| **Dashboard** (TypeScript) | [React](https://react.dev) 19.3 with [TanStack](https://tanstack.com) Router, Query and Virtual; [lightweight-charts](https://github.com/tradingview/lightweight-charts) 5.2 for price charts and [Plotly.js](https://plotly.com/javascript/) 4.2 for analytics; marked for the in-app manuals; built with [Vite](https://vite.dev) 8.3 |
| **Tests** | `cargo test` with cargo-llvm-cov; [pytest](https://pytest.org) 9.2 and [Ruff](https://github.com/astral-sh/ruff) 0.17; [Vitest](https://vitest.dev) 5.0 with Testing Library; [Playwright](https://playwright.dev) 1.64 for the end-to-end journeys; an 80% line-coverage gate on each language |
| **Tools** | Node 24 with Playwright 1.63 for the SPAN and repo-rate fetchers; Python for the one-time FYERS backfill |
| **Data and hosting** | [PostgreSQL](https://www.postgresql.org) 17 for accounts, jobs and metadata; Parquet files for results; Docker Compose on the team's server, reached through Cloudflare Tunnel and Cloudflare Access; GitHub Actions, and [`tools/ci/local.sh`](tools/ci/local.sh) to run the same checks side by side on one machine |

## Repository layout

```
crates/
  ssp-core/          the engine, a library: archive and candle readers, replay store, calendar,
                     strategy spec, simulator, costs, margin, results, metrics, adjustments, validation, What if
  ssp-app/           the dashboard's service: accounts, jobs, runs, sweeps, replay, admin, the MCP server,
                     live prices, check commands
  ssp-feed/          the market data API
python/ssp_worker/   the analytics worker: its supervisor, child and analyses
ui/                  the dashboard
migrations/          the PostgreSQL schema, embedded in ssp-app
docker/              the three images, each running as uid 10001
tests/               unit/ (included by #[path]), integration/, python/ and fixtures/; the dashboard's are in ui/tests/
tools/               local CI, the FYERS downloader, the repo-rate and SPAN fetchers, test-stack helpers
release_manager/     the release pipeline (status.sh) and the stacks' compose files
config/env.example   every environment variable the services read
docs/                manuals, plans, decisions, build logs and reports (indexed in docs/README.md)
```

## Getting started

### Run the candle-path tests

From the repository root, use Cargo with the [pinned Rust toolchain](rust-toolchain.toml). This narrow test exercises the price-ordering assumptions above without a broker account, PostgreSQL or a market data archive. The first build needs the workspace dependencies.

```sh
cargo test --locked -p ssp-core --lib 'candles::path::tests::'
```

Read the [test cases](tests/unit/core/candles/path.rs) alongside the implementation. They cover fixed price ordering, the adverse order by each leg's side, how calls and puts move relative to the underlying, and missing price data.

### Run the full checks

You need `bash`, `jq`, `git` and Docker with Compose; Rust through `rustup` (it reads `rust-toolchain.toml`) and `cargo-llvm-cov`; Node 24 (`.nvmrc`) with npm; and `uv` 0.10 with Python 3.13.

The integration tests, the worker's database tests and the end-to-end journeys need PostgreSQL. A throwaway one, with test-only credentials and its data in memory:

```sh
docker run -d --name ssp-test-postgres -e POSTGRES_USER=ssp_test -e POSTGRES_PASSWORD=ssp_test \
  -e POSTGRES_DB=strategy_space -p 127.0.0.1:54329:5432 --tmpfs /var/lib/postgresql/data postgres:17-alpine \
  -c max_connections=300
export SSP_TEST_DATABASE_URL=postgres://ssp_test:ssp_test@127.0.0.1:54329/postgres
export SSP_DATABASE_URL=postgres://ssp_test:ssp_test@127.0.0.1:54329/strategy_space
```

Each test makes its own database from `SSP_TEST_DATABASE_URL`; `cargo test` and `pytest` stop with a message pointing here when it is unset. Remove the container with `docker rm -f ssp-test-postgres`.

To run CI's checks side by side, with a PostgreSQL of their own:

```sh
tools/ci/local.sh            # Rust, Python, dashboard and release checks
tools/ci/local.sh --e2e      # and the Playwright journeys, as parallel shards
tools/ci/local.sh --help     # --plain, --images, --only <jobs>, --serial
```

Or each part on its own:

```sh
cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings && cargo test --locked
(cd python && uv run ruff check && uv run pytest ../tests/python)
(cd ui && npm ci && npm run typecheck && npm test && npm run build)
```

### Run the app locally

Build the dashboard first (`cd ui && npm ci && npm run build`), then start the app over the fixture archive on `http://127.0.0.1:47450`. Without Cloudflare Access, which is allowed on a loopback address only, every request comes as `SSP_DEV_ACCESS_EMAIL`, and the first start creates the admin account from `SSP_ADMIN_USERNAME` and `SSP_ADMIN_PASSWORD` (at least 12 characters):

```sh
SSP_HOME=$PWD SSP_HTTP_ADDR=127.0.0.1:47450 SSP_ARCHIVE_DIR=$PWD/tests/fixtures/archive \
  SSP_APP_DATA_DIR=$PWD/target/dev-data SSP_REQUIRE_ACCESS=false SSP_DEV_ACCESS_EMAIL=you@example.com \
  SSP_ADMIN_USERNAME=admin SSP_ADMIN_PASSWORD='a local password of 12 or more' \
  cargo run -p ssp-app
```

`cd ui && npm run dev` starts the dashboard's dev server, which proxies `/api` and `/health` to the app. Every variable the services read is described in the [environment template](config/env.example).

### Explore the application

The full application requires PostgreSQL, the Rust services, the React dashboard, a Python worker and compatible historical data. A production archive and access to a hosted instance are not included.

| If you want to… | Start here |
| --- | --- |
| Understand the data available for each underlying | [Market coverage](docs/manual/underlyings.md) · [TickVault capture project](https://github.com/tamagami-hi/market_data_dwndr) |
| Follow a run through the code | [Application](crates/ssp-app/) · [Backtest entry point](crates/ssp-core/src/backtest/run.rs) · [Simulator](crates/ssp-core/src/sim/) |
| Write a condition in the builder | [Expression guide](docs/manual/expressions.md) |
| Run a strategy on candles | [Candle runs](docs/manual/expressions.md#in-an-ohlc-run) · [Strategy document](docs/manual/strategies.md) |
| Search parameters without fooling yourself | [Sweeps, walk-forward and the hold-out](docs/manual/sweeps.md) |
| Read historical data from another application | [Feed API](docs/manual/feed-api.md) · [Feed service](crates/ssp-feed/) |
| Ask Claude about your runs | [Connect Claude](docs/manual/claude.md) |
| See how the rest of a day could go | [What if](docs/manual/what-if.md) · [Its engine](crates/ssp-core/src/whatif/) |
| Configure the services | [Environment template](config/env.example) · [Containers and deployment](docs/manual/containers-and-deployment.md) |

## Deployment

[`release_manager/status.sh`](release_manager/README.md) builds a versioned, checksummed bundle, ships it over SSH and deploys it on the server. The deploy is health-gated and rolls back to the previous release on its own if the health check fails. A separate [test stack](docs/manual/test-stack.md) on the same server takes a release first. The services listen on loopback only and are reached through Cloudflare Tunnel, with Cloudflare Access in front.

## Contributing

Read the [repository rules](RULES.md) before making changes. The [documentation index](docs/README.md) covers design decisions, implementation history and verification reports.

## License

No license has been granted. All rights reserved.

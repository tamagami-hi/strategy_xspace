# The architecture

**Status: decided 2026-10-29 by the operator's answers (PRJ-4 to PRJ-7, STK-3 to STK-7, ACC-1 to ACC-5, the engine's ENG-1 to ENG-8, PY-1, PY-2, ANA-6, ANA-7, the market data library's CACHE-2, BAR-2, BAR-4, FEED-1, FEED-3), the names and the split being the planning agent's build choices; revised the same day when the operator removed Python strategies, held backtesting during market hours and made results adjustable after a run, and again after two readiness reviews (the data mode on the run, sweeps over declared parameters, the hold-out, day registration, the toolchain). Built so far: §2's workspace, crates, images and CI (A0, 2026-10-29); `ssp-core::archive` for the index chain files and `ssp-app check decode` (A1, 2026-10-30); `ssp-core::registry` and `ssp-core::calendar` for index chains and `ssp-app check register` (A2, 2026-10-30); `ssp-core::access` and `ssp-app`'s `http`, `auth`, `jobs`, `admin`, `db`, `catalogue` and `clock`, with its two admin subcommands (A6, 2026-10-31, the `product` track); `ssp-core::archive` for the stock and index F&O matrices, with `check decode` over them (B1, 2026-10-31, the `data` track); `ssp-core::registry` and `ssp-core::catalogue` for the matrices (their stocks, futures and spot legs, the Kite tokens and lot sizes as attributes), and `check register` with the admin rows file, the market table and the catalogue (B3, 2026-10-31, the `data` track). Corrected 2026-10-30 for the operator's scope (PRJ-9): one exchange classifier, the underlyings named by the archive and the catalogue of what can be backtested with its two routes (§2), and the feed's role reading four admin tables (§1, §5, §7, §8); a memory budget per job inside `ssp-app`'s cap (§6); and `backtest`, the run's one entry point, fixed for the parallel tracks of [parallel-build](parallel-build.md) (§2).** This is the backbone every other plan uses: the names of services, crates, modules, directories, ports and environment variables are fixed here, and a plan that needs another name adds it here first.

**B4 DATA status (2026-11-03): built**, the archive-backed multi-source day/view, derived bars, warm-up and one-day data clock controls ([DATA build log](../../market_data/build-log.md#b4-datas-part-the-view-clock-and-derived-bars-2026-11-03)). The store is still B2; ENGINE's B4 fills/runs and PRODUCT's replay sessions remain unfinished. This plan stays in `next/`.

## 1. The shape

```
                    Cloudflare (Access: Google for people, service tokens for applications)
                                │  tunnel "beus"
                         host nginx :80  (admits only 127.0.0.1 / ::1, as env_home's site does)
              ┌─────────────────┴──────────────────┐
     /api/feed/…  → 127.0.0.1:47451        everything else → 127.0.0.1:47450
              │                                    │
        ┌─────┴─────┐                      ┌───────┴────────┐       ┌──────────────┐
        │ ssp-feed  │                      │    ssp-app     │◄─────►│ ssp-postgres │
        │ Rust/axum │                      │   Rust/axum    │       │ (internal)   │
        │ read-only │                      │ dashboard, API │       └──────▲───────┘
        └─────┬─────┘                      │ builder runs,  │              │ jobs
              │                            │ replays, store │       ┌──────┴───────┐
              │                            └───────┬────────┘       │  ssp-worker  │
              │                                    │                │ Python       │
              ▼                                    ▼                │ analytics on │
   /data/archive (ro)  /data/candles (ro)  /data/store (rw app,     │ stored       │
                      broker candles      ro feed)    /app/data    │ results      │
   tickvault's files                                   (rw app,     └──────────────┘
                                                        worker)
```

`ssp-feed` also reaches `ssp-postgres` on the internal network, as the role `ssp_feed`, which can only read four admin tables (§5, §7).

| Container | Image | Language | Owns | Port (loopback) |
| --- | --- | --- | --- | --- |
| `ssp-app` | `ssp-app` | Rust (axum, tokio) | the dashboard (served from `/app/ui/dist`), accounts, sessions and sharing, the strategy store, the job queue and its market-hours hold (PRJ-6), builder runs, sweeps, single-day replays, the replay store's transcoder, per-run metrics and post-run adjustments (ANA-6), the admin pages | 47450 |
| `ssp-worker` | `ssp-worker` | Python 3.13 with the libraries of [analytics-plan](../../engine/next/analytics-plan.md) §11 | the analyses and their Plotly figure specifications, computed from stored results after every run, sweep, walk-forward and adjustment (PY-1, PY-2); it runs no user code | none |
| `ssp-feed` | `ssp-feed` | Rust (axum) | the market data API for the operator's other applications (FEED-1): finished archived days only (FEED-3, FEED-4), stateless and read-only; no live tailer or broker request. For the IV and Greeks of its chains it reads `risk_free_rates` and `market_sessions`, and for what can be backtested (`GET /api/feed/v1/underlyings`) `lot_sizes` and `charge_rates` with them, through a read-only database role, `ssp_feed`, reloading them every minute | 47451 |
| `ssp-postgres` | `postgres:17-alpine` (pinned upstream by digest) | | the database `strategy_space`: users, sessions, shares, strategies and their versions, runs, adjustments, jobs, sweeps, hold-outs, the trial ledger, admin tables | none (internal network) |

Three images are built from this repository (`docker/app.Dockerfile`, `docker/worker.Dockerfile`, `docker/feed.Dockerfile`) and shipped by `release_manager/` (`app.tar.gz`, `worker.tar.gz`, `feed.tar.gz`); Postgres is pulled on the VPS. **The three built containers run as uid 10001** (SRC-4), with a read-only root filesystem, a `/tmp` tmpfs, `no-new-privileges` and every capability dropped, as env_home's `cbl-app` does. **`ssp-postgres` is the exception:** the official image runs as its own `postgres` user, which must own its data directory, so it keeps its image's user, its data in the named volume `ssp_pg_data`, `no-new-privileges`, and only the internal network, as env_home's `cbl-postgres` does.

## 2. The repository

```
Cargo.toml                      the workspace (edition 2024)
rust-toolchain.toml             channel 1.98 with rustfmt, clippy and llvm-tools (cargo-llvm-cov)
.nvmrc                          24
crates/
  ssp-core/                     the engine: a library (ENG-6)
  ssp-app/                      library `ssp_app` and binary `ssp-app` (src/main.rs only starts it, so tests/integration/app/ can call it)
  ssp-feed/                     library `ssp_feed` and binary `ssp-feed` (src/main.rs only starts it, so tests/integration/feed/ can call it)
python/
  ssp_worker/                   the worker: the supervisor (claiming, leases, the market-hours check), the child,
                                the analyses and their Plotly figures ([analytics-worker](../../engine/next/analytics-worker.md) §4)
ui/                             React + Vite + TypeScript (STK-4)
migrations/                     0001_init.sql, 0002_seed_costs.sql, then one file per change; embedded in ssp-app (sqlx) and applied at start
docker/                         app.Dockerfile, worker.Dockerfile, feed.Dockerfile (each runs as uid 10001)
tests/
  unit/core/  unit/app/  unit/feed/
                                RULES.md rule 12: tests/unit/<crate>/<module>.rs, each included into its module with
                                #[cfg(test)] #[path = "../../../tests/unit/<crate>/<module>.rs"] mod tests;
  integration/app/  integration/feed/
                                HTTP, database and job-queue tests, declared as [[test]] targets (path = "../../tests/integration/…")
                                in each crate's Cargo.toml; they need a Postgres named by `SSP_TEST_DATABASE_URL` (CI's service, or
                                locally the throwaway container `ssp-test-postgres`, README); each test makes a database
                                of its own and drops it, and they fail rather than skip when the variable is unset
  python/                       pytest, mirroring python/
  fixtures/                     small archive days written once by a committed generator (build-order A1), their expected
                                outputs, and the tickvault commit they came from; never real data in git
ui/tests/                       Vitest and Playwright
config/env.example              every variable, mirrored in release_manager's .env.example
release_manager/                as built in phase 0, extended in §7
docs/
```

No crate is built as a Python module: nothing in Python calls the engine, and the worker reads the Parquet files the engine wrote (ENG-6, PY-2).

### The toolchain (build choices; each Rust crate's version and features are declared once in `[workspace.dependencies]` (A0), and Cargo.lock pins each when its first reader lands; the Python and npm lockfiles pin the rest)

| Part | Choice |
| --- | --- |
| Rust | 1.98 stable (`rust-toolchain.toml`), edition 2024; `cargo-llvm-cov` for coverage |
| Rust crates | `axum`, `tokio`, `sqlx` (features `postgres`, `migrate`, `runtime-tokio`, `tls-rustls-aws-lc-rs`, `macros`, `uuid`, `time`, `json`; migrations embedded with `sqlx::migrate!`, its `_sqlx_migrations` table being the schema version), `jsonwebtoken` (feature `aws_lc_rs`: the `rust_crypto` backend pulls `rsa` 0.9.10, RUSTSEC-2023-0071, unpatched, which fails `cargo audit`; so aws-lc-rs is the one crypto library, for the JWT and for TLS), `argon2`, `arrow` and `parquet` (the same major version), `zstd`, `crc32c` 0.6.8 (the registry's record checksum, CRC-32C, [security-id-plan](../../market_data/next/security-id-plan.md) §3: hardware-accelerated with a software fallback, MIT or Apache-2.0, its latest release, 2024-06-09), `blackscholes` 0.24.0 (ENG-7), `schemars` (the builder's JSON Schema for `GET /strategies/schema`), `serde` and `serde_json`, `rayon` (sweeps), `tracing` and `tracing-subscriber`, `time` (IST dates); the registry's `registry.lock` uses std's `File::try_lock` (stable since Rust 1.89), so no lock crate |
| Python | 3.13 with `uv` (`uv.lock`); `psycopg` 3 (the job queue), `polars`, `pyarrow`, `numpy`, `scipy`, `statsmodels`, `arch`, `hmmlearn`, `plotly`; `ruff` and `pytest` with `pytest-cov` |
| Dashboard | Node 24 (`.nvmrc`), npm (`npm ci`, `package-lock.json`); Vite, React, TypeScript, TanStack Router and TanStack Query, lightweight-charts, plotly.js, Vitest and Testing Library, Playwright |
| Database | `postgres:17-alpine` |

### `ssp-core`'s modules

The names below are the ones every plan uses. Each is a directory of files of 200–400 lines (rule 14).

| Module | Holds | Plan |
| --- | --- | --- |
| `exchange` | **the exchange classifier, the one place an underlying's exchange is kept** (PRJ-9): a row per index, `BANKEX` and `SENSEX` on BSE (derivatives segment BFO), `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `NIFTY` and India VIX (`INDIAVIX`) on NSE (NFO), and one rule for stocks: every F&O stock is NSE's (NFO). `Exchange` (`Nse`, `Bse`, named `NSE` and `BSE`, each naming its derivatives segment `NFO` or `BFO`), `UnderlyingKind` (`Index`, `Stock`) and `exchange_of(kind, name) -> Option<Exchange>`, `None` for an index it has no row for. Its `Exchange` replaces A2's `calendar::market::Exchange`, and `registry::key`'s four codes (`NSE`, `BSE`, `NFO`, `BFO`) are derived from it and the key's kind. Compiled into `ssp-core`, so every binary and every `ssp-app check` runner reads it with no database and no file (below) | [security-id-plan](../../market_data/next/security-id-plan.md) §2 |
| `tables` | the rows of the admin tables of [data-model](data-model.md) §2 as plain data, which `ssp-app` and `ssp-feed` load from Postgres and pass in, so no other module queries the database: `SessionRow` and `HolidayRow` (A2's, moved here from `calendar::market`), `LotSizeRow`, `ChargeRow`, `RiskFreeRateRow` and `BrokeragePlanRow`, each with its table's columns but the audit trail's (`source`, `note`, `description`, `verified_by`, `verified_at`, `entered_by`, `entered_at` and a holiday's `id`), which only the admin pages show; and the one lookup of the row in force (a session, a holiday or a rate by the trading date, a charge by the fill's date, a lot size by the contract's expiry) | [data-model](data-model.md) §2, [simulator](../../engine/next/simulator.md) §6 |
| `archive` | tickvault's framing, the index chain (schemas 1 and 2; a schema-1 index day is marked `axis_untrusted` and a schema-1 frame whose vectors differ in length from the header's axis is refused, row 28; the underlying is its folder's name under `INDICES/`, any name of capital letters and digits, compared byte by byte, never one of a fixed list), the stock and index F&O matrices, `.pN` segments merged by timestamp, streaming zstd, validation that refuses a malformed frame; a streaming per-frame axis scan for registration (A2); chain and matrix day projections in two reads, with complete streaming source fingerprints compared before returning a day (B4 DATA). Archived files only (FEED-3) | [tickvault-archive](../../market_data/reference/tickvault-archive.md), [simulator](../../engine/next/simulator.md) §2 |
| `registry` | the security-id registry: canonical keys, dense `u32` ids, the append-only versioned file, attributes; each day's record keeps tickvault's header rate as `tickvault_rate`, never used (ENG-8); day registration in archive order (`register_archive`: each day's index chains by name, then from B3 its `INDICES_FnO` and `STOCKS` matrices; `ssp-app check register` calls it from A2, the `registry_check` job from A6, §3), which lists the source-days of an underlying `exchange` has no row for as `unclassified` and registers none of them (an `INDICES_FnO` day naming one waits whole), and from B3 the matrices' Kite tokens and lot sizes as attribute records | [security-id-plan](../../market_data/next/security-id-plan.md) |
| `store` | the columnar replay store: writer (transcode), reader (positional reads, blocks), manifest, budget and eviction | [replay-store-plan](../../market_data/next/replay-store-plan.md) |
| `candles` | the broker candle reader, built against tickvault's real files once they exist (BAR-4: one file per day) | [candles-plan](../../market_data/next/candles-plan.md) |
| `calendar` | the days present per source and whether each index day's axis is trusted (row 28), expiries (from each file's header), DTE in calendar days (ENG-9), sessions from `market_sessions` for the underlying's exchange (`exchange`), trading days from the data and, for today and later, from `exchange_holidays`; whether the market is open now (PRJ-6, both exchanges, PRJ-8) | [simulator](../../engine/next/simulator.md) §2 |
| `catalogue` | **what can be backtested** (PRJ-9): every underlying the archive holds, its kind and exchange from `exchange`, the instruments it has with their days, its untrusted days (row 28), and whether each instrument can be backtested over a range, with fixed reasons when it cannot, from the archive's days and the `tables` lot sizes, charges and sessions; one answer for `GET /api/v1/market/underlyings`, `GET /api/feed/v1/underlyings`, the builder's validation and a run's | [http-api](http-api.md) §8 |
| `clock` | `Clock<S: Opens>` across archive days, with the default chain source retained and `Sources` opening the selected chain/matrices as one shared `SourceDays`, all planned under one explicit day budget before cells exist; at most two open days, prefetch unreachable from the view. `clock::replay::Replay` controls one owned day without prefetch, with bounded seek/paused step and exact fractional time at 1/2/5/10/30/60 (B4 DATA) | [simulator](../../engine/next/simulator.md) §2, §7 |
| `view` | `View<D: Holds>` over the chain and independently clocked matrices at or before *t*, exact gaps and ages, B3 ids and visible-header future expiry resolution; source-specific derived bars, their closed prefixes and lookback shortages, and prior-only one-day-at-a-time warm-up that validates relative chain identity (B4 DATA). Strategy positions remain the simulator/interpreter's | [simulator](../../engine/next/simulator.md) §3 |
| `greeks` | Black-76 through the `blackscholes` crate, the forward from put-call parity, IV (ENG-7), with the admin's risk-free rate in force on the day (ENG-8) | [simulator](../../engine/next/simulator.md) §8 |
| `expr` | the expression language and its indicators, for the builder's conditions | [strategy-spec](../../engine/next/strategy-spec.md) §8 |
| `spec` | the builder's document types, validation and interpreter | [strategy-spec](../../engine/next/strategy-spec.md) |
| `sim` | orders, fills, spread slippage, positions, expiry settlement, P&L in paise | [simulator](../../engine/next/simulator.md) §4–§6 |
| `costs` | lot sizes and charges from the `tables` rows, by date, instrument kind and the underlying's exchange (`exchange`) (SIM-4) | [simulator](../../engine/next/simulator.md) §6 |
| `results` | the trade list, fills, daily P&L, equity curve and event log, written as Parquet | [data-model](data-model.md) §3 |
| `adjust` | a finished run's adjustments (ANA-6): the slippage percentage over its stored fills with their charges recomputed (SIM-3), the day filters over its stored days, the adjusted daily series and metrics | [analytics-plan](../../engine/next/analytics-plan.md), [simulator](../../engine/next/simulator.md) §5 |
| `metrics` | the per-run metrics computed in Rust at the end of every run and for every adjustment | [analytics-plan](../../engine/next/analytics-plan.md) §2 |
| `backtest` | the run of [simulator](../../engine/next/simulator.md) §1 over a range: `run(input, progress, stop)`, the one function the `builder_run` job and `ssp-app check run` call. It refuses what `catalogue` cannot back, walks the days with `clock`, `view`, `spec`, `sim` and `costs`, and writes the run's files with `results`, `adjust` and `metrics` | [simulator](../../engine/next/simulator.md) §1 |
| `sweep` | grids and random draws over a strategy's declared parameters, walk-forward splits, the hold-out (VAL-3), the trial ledger (VAL-1) | [analytics-plan](../../engine/next/analytics-plan.md) §4 |
| `feed` | the queries the market data API will answer over finished archived days, the store and broker candles when available, shared by `ssp-feed` and the dashboard's charts; no live capture input (FEED-3, FEED-4), still B10 | [feed-api-plan](../../market_data/next/feed-api-plan.md) |
| `access` | verifying a Cloudflare Access JWT (signature against the team's keys, audience, issuer, expiry), with no web framework in it, so `ssp-app` and `ssp-feed` share one implementation | [accounts-and-access](accounts-and-access.md) §2, §6 |

**The exchange is read in four places and nowhere else** (PRJ-9: "exchange should not matter for strategy space"): the key's spelling (`registry::key`: `NSE` or `BSE` for a spot, India VIX or a stock, `NFO` or `BFO` for an option or a future, SID-3), the charges (`costs`, by `charge_rates.exchange`), the session hours and the holidays (`calendar`, by `market_sessions.exchange` and `exchange_holidays.exchange`). Each takes it from `exchange`, and `catalogue` reports it. No other code branches on it, a strategy never names one (the builder's document has no such field, [strategy-spec](../../engine/next/strategy-spec.md) §2), and the market-hours hold reads both exchanges' sessions without asking which underlying (PRJ-8).

**StrategySpace backtests whatever tickvault saves** (PRJ-9): every index chain (NIFTY, BANKNIFTY, FINNIFTY, MIDCPNIFTY, SENSEX and BANKEX today), India VIX, the index futures, and the F&O stocks with their futures. Nothing in the engine is NSE-only or BSE-only. **What can be backtested comes from the data, not from a list in code.** The underlyings are the archive's folders under `INDICES/` (and, from B3, the rows of the matrix files' headers), each with its days. `exchange`'s rows are the only list. An index folder `exchange` has no row for is listed by `catalogue` as `unclassified`, its days are neither registered nor run, and nothing guesses its exchange (rule 5). **A row never changes once its underlying's first key is registered** (SID-2, rule 9): the registry's key records hold each key's exchange, and the reader refuses a record whose exchange differs from its classified underlying's row, so a changed row fails the golden registries' tests ([security-id-plan](../../market_data/next/security-id-plan.md) §3). A row is added by a release once the operator has confirmed the new index's exchange, in a question row whose meanwhile is "listed, not registered, not runnable" (rule 18), since its keys are kept for good (SID-3).

`ssp-app` adds `http` (routes), `auth` (the app's own login and sessions, on top of `access`), `jobs` (the queue, its runner and the market-hours hold), `replay` (live sessions), `admin`, `db`, `catalogue` (the snapshot of the catalogue's inputs, from which each answer of what can be backtested is built in memory) and `clock` (the injected clock the hold, the sessions and the rate reminder read), and the subcommands `ssp-app admin reset-password` and `ssp-app admin set-email`, and the headless evidence runners `ssp-app check decode --archive <dir> [--underlying X] [--from D] [--to D]` (built in A1 for the index chain files under `INDICES/`, and from B1 for the stock and index F&O matrices under `STOCKS/` and `INDICES_FnO/` too, which it decodes when their folder exists and no `--underlying` is given: each file streamed through zstd and every frame checked, the dates inclusive and each optional; as JSON on stdout, per chain day its expiry, `axis_untrusted`, schema versions, kept frames, duplicates, refused frames, first and last kept timestamp, raw bytes, decode time and rate and any refusal of the day, per file its header, the counts tickvault's `scan_frames` gives, its torn tail, valid frames, refusals by kind and sequence resets; under `matrix_days`, per matrix day its `source` (the folder) and date with the same counts, and per file its header's trading date, rows, futures and rate; then the entries it `ignored` and the totals over every file; one summary line on stderr; exit 0 when nothing was refused whole, 1 when a file or a day was or the folder has no `INDICES/`, 2 on a usage error; it needs no environment, database or network), `ssp-app check register --archive <dir> --registry <dir> [--admin <file>] [--data <dir>]` (A2, the operator's evidence: registers every archived day not yet in the folder's `registry.v1.log`, the index chains and from B3 the `INDICES_FnO` and `STOCKS` matrices, in archive order, through the function the `registry_check` job calls from A6, creating the file when the folder has none, then runs the rebuild check of [security-id-plan](../../market_data/next/security-id-plan.md) §3 over the whole log; from B3, `--admin` names the admin rows file, a JSON object of admin tables by their [data-model](data-model.md) §2 names, each row an object of its table's columns by name, so a dump of the tables reads as it stands (audit columns are read and left, a table left out has no rows, and anything but an object of tables is a usage error), of which it reads `market_sessions`, `risk_free_rates`, `lot_sizes` and `charge_rates`, and `--data`, which needs `--admin`, writes the market row of every registered index day whose file under `<dir>/market/daily/` has none, as the `registry_check` job does; as JSON on stdout: the dates and source-days registered, each with its `source`, those already registered, those refused with their reasons, those `unclassified` (from A3: an index `exchange` has no row for, neither registered nor refused, which leave the exit code alone; from B3 an `INDICES_FnO` day naming one, with its `underlyings`) and the entries it `ignored`, the log's bytes, records and any torn tail it truncated, the ids per underlying and kind with their first and last keys and days seen, whether the rebuild reproduced every record, from B3 `market` with `--data` (the rows written and refused, per underlying its registered days and the rows its file holds, and the days still without one) and `catalogue` (http-api §8's object with no range, from the archive, the registry and the admin rows given), each phase's wall time and the process's peak resident memory, `VmHWM` from `/proc/self/status`; one summary line on stderr; exit 0 when nothing was refused and the rebuild reproduced the log, 1 when a source-day or the registry was refused (a bad record, or `registry.lock` held by another writer), the rebuild differs, a registered index day is left without its market row, or the archive has no `INDICES/` (then no registry file is made), 2 on a usage error, a registry folder that does not exist among them; it needs no environment, database or network), and `ssp-app check run --archive <dir> --registry <dir> --admin <file> --strategy <file> --from D --to D --out <dir> [--adjustment <file>]` (A7, the operator's evidence for Stage A's gate: the builder document in `--strategy` run through `backtest::run`, the function the `builder_run` job calls, over its own underlying's archived days from `--from` to `--to` inclusive, per second, with the fill model `next_touch`, no capital, no brokerage plan and no untrusted day; the registry is the folder's `registry.v1.log` as `check register` left it, read and never written, an absent log being an empty registry; `--admin` names an admin rows file of `check register`'s shape above, of which it reads `market_sessions`, `lot_sizes` and `charge_rates`, the rows the job reads from Postgres; the run's files are written to `<out>/run/`, which must not exist yet; `--adjustment` names a JSON object of one adjustment's settings as `run_adjustments.settings` stores them ([data-model](data-model.md) §2: `slippage_pct_ppb`, `slippage_scope`, `vix`, `dte`, `weekdays`, `excluded_dates`), applied to the finished run as `POST /runs/{id}/adjustments` applies it; as JSON on stdout: the underlying, the range, the days run and traded, the days left out with why, the base view's metrics, the adjustment's settings and metrics, the rows used, the largest open day (its date and heap bytes, beside the engine's budget for one day), found by opening each run day's columns again after the run, each phase's wall time and the process's peak resident memory, `VmHWM`; one summary line on stderr; exit 0 when the run finished, 1 when the engine refused it or a file could not be written, 2 on a usage error, a missing folder, an `<out>/run/` that exists, and a file that cannot be read or is no valid strategy document, rows file or settings among them; it needs no environment, database or network), used by build-order A1, A2 and A7 in a throwaway container; `ssp-feed` adds its own `http`. Neither holds market logic: that is all `ssp-core`.

**Fixed names the plans share:** first, **what can be backtested** (PRJ-9): the routes `GET /api/v1/market/underlyings` (`ssp-app`, any signed-in user) and `GET /api/feed/v1/underlyings` (`ssp-feed`, a service token), which answer `catalogue`'s one object, its reason codes `unclassified`, `no_tradable_instrument`, `no_days`, `no_trusted_days`, `no_lot_size`, `no_charge_rate` and `no_session`, and the error code `not_backtestable` with which a run, a sweep, a walk-forward or a hold-out spend is refused ([http-api](http-api.md) §8; [feed-api-plan](../../market_data/next/feed-api-plan.md) §4); the session cookie `ssp_session` and the CSRF header `X-SSP-CSRF` ([accounts-and-access](accounts-and-access.md) §5); the job kinds `builder_run`, `sweep`, `walk_forward`, `analysis`, `transcode`, `registry_check` and the `NOTIFY` channel `ssp_jobs` ([data-model](data-model.md) §2); the reason `requeued_at_open` in `jobs.last_reason` and the error codes `market_open` (PRJ-6) and `holdout_locked` (VAL-3) ([http-api](http-api.md)); the acceptance lines each image prints when started with no configuration: `ssp-app` `configuration incomplete` and `serving the dashboard from /app/ui/dist`, `ssp-feed` `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, `ssp-worker` `worker configuration incomplete` and `worker waiting for jobs`.

## 3. How work flows

**A run** (a backtest over a date range):

1. The dashboard posts a run: a strategy version, a date range, `data_mode` (`per_second`, `ohlc` or `hybrid`) and `bar_timeframe` (ENG-3, ENG-4), the fill model (SIM-1), the capital (ANA-7) and the brokerage plan (SIM-4, or none). The data mode belongs to the run, not to the strategy. The day filters and the slippage percentage are the version's own (its base view).
2. `ssp-app` validates it: the series the document uses against the data mode (`E_SERIES_FOR_MODE`, `E_BAR_TIMEFRAME`), the range against the strategy's locked hold-out (`409 holdout_locked`, VAL-3); then writes a `jobs` row (`queued`). Nothing runs inside the HTTP request.
3. The run is claimed by `ssp-app`'s job runner from the `jobs` table (`SELECT … FOR UPDATE SKIP LOCKED`, woken by `LISTEN/NOTIFY`), so a crash leaves the job claimable again once its lease lapses. Nothing is claimed while the market is open (the hold, below), and a run is not claimed until the registry covers every day of its range (day registration, below).
4. The runner walks the days in order, leaving out index days whose axis is untrusted (row 28) unless the run asked for them (`include_untrusted_days`); the run lists the days it left out. Each day is opened from the store if it is built, else straight from the archive (the replay store plan §3), and the next day is prefetched on another thread. An intraday strategy trades every day its other rules allow, its filters set aside for the base view of step 6; a BTST or positional strategy applies its filters here (ANA-6).
5. Every second (or bar) the clock advances, the view is updated, the strategy decides, the simulator fills at *t + 1* and charges, and the results writer appends. The fills carry no percentage slippage (SIM-3).
6. At the end: the Parquet files are closed; `adjust` applies the **base view** (the version's own filters and slippage percentage, [simulator](../../engine/next/simulator.md) §10), `metrics` writes its metrics, and the view's tables are written to `analysis/base/view/`; the run is recorded as a trial; in the same transaction that marks the job `done`, an `analysis` job is queued for the worker (PY-2).
7. Progress (days done, P&L so far) is written to the job row at most once a second, and the dashboard reads it over server-sent events. A background run never sends frames (ENG-5).

**An adjustment** (ANA-6): `POST /api/v1/runs/{id}/adjustments` with new settings. `adjust` reads the run's stored fills and daily rows, applies the slippage percentage to every fill it covers (recomputing that fill's charges at the adjusted price) and the day filters to the days, answers with the recomputed metrics, writes the view's tables to `analysis/<adjustment_id>/view/`, records a trial in the family's ledger (VAL-1), and queues an `analysis` job. Settings the run already has reuse their adjustment and its analysis. It runs inside the request: a run's files are small (a target of under a second, measured in the build, rule 19), and the test is never run again.

**A replay** (one day, watched): `ssp-app` holds a session per user in memory with its clock; the browser drives it (play, pause, seek, speed 1x–60x) and receives a coalesced state at most three times a second over server-sent events (ENG-5). A strategy attached to a replay runs exactly as in a run.

**A sweep or a walk-forward** is one `sweep` or `walk_forward` job; its trials run inside it on `ssp-app`'s thread pool, many at once, with no job per trial. A sweep names only the strategy's declared `parameters` ([strategy-spec](../../engine/next/strategy-spec.md) §2): a grid is their Cartesian product; a random sweep draws `samples` combinations uniformly from their declared values with a recorded `seed`. **Each trial is a `runs` row** (`kind = 'trial'`, its `sweep_id`, `trial_index` and `parameters`) that writes fills, daily and trades but no equity curve, and events only for errors; every trial is recorded in the ledger (VAL-1). When the job finishes, an `analysis` job follows. For an intraday strategy the day filters and the slippage percentage are not swept: they are adjustments, which may be applied to any trial run.

**An analysis** is claimed by `ssp-worker`, which reads only the view Rust wrote and the per-day market table (§4), and writes `report.json`, `tables/`, `figures/` and `manifest.json` beside the view ([data-model](data-model.md) §3, [analytics-worker](../../engine/next/analytics-worker.md)). Its `jobs` row, not its folder, says whether it has finished. A user may also ask for another analysis (a comparison, other parameters, another seed).

**The market-hours hold** (PRJ-6). The job runners of `ssp-app` and `ssp-worker` claim nothing while **either exchange's** F&O session in force is open on that exchange's trading day: `calendar` answers from `market_sessions` (each exchange's `fo` open and close in force on the date) and `exchange_holidays` (a weekday is a trading day for an exchange unless a row for that exchange lists it; an empty table means every weekday is one). NSE and BSE both have F&O rows (BSE's for SENSEX and BANKEX), so a holiday releases the hold only when both exchanges list it (PRJ-8). A session is open from its open, inclusive, to its close, exclusive, in IST, and `expiring_index_close` does not end it; a trading day with no `fo` row in force for an exchange is held all day, since its hours are unknown (rule 5). Jobs created then stay `queued`, and the API says when they will start (the close in force). At the open, a running job stops at its next check (a run between seconds, a sweep between trials, a walk-forward between folds, an analysis between steps), its partial output is removed, and it returns to `queued` with `last_reason = 'requeued_at_open'`; a sweep's finished trials and a walk-forward's finished folds stay and are not run again. A replay with a strategy attached is refused while the session is open (`409 market_open`), and one already playing at the open stops with that error. Signing in, building strategies, reading results, applying adjustments (their analyses wait for the close), replaying a past day without a strategy and the market data API are not held. `GET /api/v1/market/status` reports the hold.

**Archived days in the feed** (FEED-3, FEED-4): a day exists for StrategySpace only once tickvault has saved and compressed it in the archive. B10 serves those finished days; it reads no capture folder and makes no broker request. Today's data belongs to the operator's other applications' broker APIs ([feed-api-plan](../../market_data/next/feed-api-plan.md)). Derived bars remain separate from broker candles.

**Day registration** (`registry_check`, a system job: `jobs.owner_id` is null). For each archived day not yet registered, in archive order, it appends the day's new keys to the registry and writes the day's row of the per-day market table `market/daily/<UNDERLYING>.parquet` (§4). It is queued at `ssp-app`'s start and after each close once that day's archive file exists (`calendar` watches for it), it does not depend on the store's budget, and it is held during the session like every job. The registration is the function `register_archive` in `ssp-core::registry` (A2's `register_index_chains`, which B3 widened to the matrices and renamed), run by `ssp-app check register` (§2); A6 queues it as this job, which also writes the row of every registered index day whose market file has none (the `product` track's `37cddcb`).

**The store** is built by `ssp-app`'s transcoder as `transcode` jobs: after each close once the day's archive file exists and registration has covered it (no fixed time), on the admin's request, or behind the first replay of a day not yet stored (during the session that replay reads straight from the archive instead). With no budget set the store is unconfigured and nothing is transcoded; runs read the archive. `ssp-feed` only reads the store; `ssp-worker` never sees it.

## 4. Storage on the VPS

| Host path | In the containers | Mode | What |
| --- | --- | --- | --- |
| `/srv/data/DATA_DOWNLOADER/ARCHIVE` | `/data/archive` | ro, `ssp-app` and `ssp-feed` | tickvault's sessions (SRC-1, rule 4) |
| tickvault's candle root (BAR-4; proposed `/srv/data/DATA_DOWNLOADER/CANDLES`, one file per day) | `/data/candles` | ro, `ssp-app` and `ssp-feed` | the broker's candles (BAR-2); mounted once tickvault writes them |
| `/srv/backup/market_data_cache` | `/data/store` | rw `ssp-app`, ro `ssp-feed` | the replay store (CACHE-1 to CACHE-3), and the rebuildable index of candle headers `/data/store/candles-index/`, built by `ssp-app` and read by `ssp-feed` |
| `/srv/dev_stack/STRATEGY_SPACE/data` | `/app/data` | rw `ssp-app` and `ssp-worker` (the worker's only mount) | the registry, the per-day market table (`market/daily/<UNDERLYING>.parquet`, written by `registry_check`), per-user results (Parquet), views and analysis output; on the SSD |
| `/srv/dev_stack/STRATEGY_SPACE/data/registry` | `/app/data/registry` | ro, `ssp-feed` only | the registry, which `ssp-feed` follows by its length as `ssp-app` appends ([security-id-plan](../../market_data/next/security-id-plan.md) §3) |
| named volume `ssp_pg_data` | `/var/lib/postgresql/data` | `ssp-postgres` only, as its image's `postgres` user | the database `strategy_space`; dumped before every deploy (§7) |

`/app/data` is laid out per user (`users/<user_id>/runs/<run_id>/…`); the full layout is in [data-model](data-model.md) §3. The registry is `/app/data/registry/`, never in the evictable store (the security id plan §3).

## 5. Security in one pass

The full plan is [accounts-and-access](accounts-and-access.md).

- **People:** Cloudflare Access (Google, the team's emails) → nginx (loopback peers only) → `ssp-app`, which verifies the Access JWT (`Cf-Access-Jwt-Assertion`: signature against the team's keys, audience, expiry) and then its own session cookie, whose account must be bound to the same email (ACC-1). Passwords are Argon2id; sessions are server-side rows, cookie `HttpOnly; Secure; SameSite=Strict`; state-changing requests also need a CSRF header; failed logins are rate-limited per account and per address.
- **Ownership and sharing:** every user-owned row and file belongs to its owner; a result shared read-only with a named user, a copy of a strategy given to one, and the admin's read-only view of everyone's strategies and results (ACC-5) are the only ways across.
- **Applications:** Access with a service token on `/api/feed` (ACC-4) → nginx → `ssp-feed`, which verifies the Access JWT of the feed's own Access application. Its database role `ssp_feed` has `SELECT` on four admin tables, `risk_free_rates`, `market_sessions`, `lot_sizes` and `charge_rates`, and nothing else, so a fault in the feed can neither read users' data nor write anything. (It read two until 2026-10-30; the catalogue of what can be backtested needs the lot sizes and the charges, and they are no user's data.)
- **No user code:** users write strategies only in the builder (ENG-2); the worker runs only the project's own analyses on stored results, as uid 10001 with the hardening of §1, so no per-run sandbox is needed.
- **No order path anywhere** (rule 1): no crate depends on a broker client.

## 6. Resources

DEP-6 caps the stack at 4 cores and 4 GiB. The split, to be measured and adjusted by the build (rule 19), never raised without the operator (rule 8):

| Container | CPUs | Memory | Why |
| --- | --- | --- | --- |
| `ssp-app` | 1.5 | 1.25 GiB | builder runs, sweeps on a thread pool, transcodes, replays, adjustments |
| `ssp-worker` | 1.5 | 2 GiB | the analyses (numpy, statsmodels); two at a time |
| `ssp-feed` | 0.5 | 256 MiB | stateless reads |
| `ssp-postgres` | 0.5 | 512 MiB | small tables; the bulk is Parquet |

**Inside `ssp-app`'s 1.25 GiB** (1,280 MiB), the memory is budgeted per job, so the concurrency below fits it by construction ([simulator](../../engine/next/simulator.md) §2):

| What `ssp-app` holds | Memory |
| --- | --- |
| the process: the HTTP server, sessions, the registry and the catalogue in memory, the database pool, adjustments computed in a request | 96 MiB |
| each builder job (a run, a sweep or a walk-forward; `max_builder_jobs` = 2): at most two open days of 160 MiB each, held as shared read-only columns (`DayColumns`), and 64 MiB for the rest | 2 × 384 MiB |
| the one system job at a time (`registry_check`, which streams a day's axes and opens each new day's bid and ask columns for its market row; `transcode`, B2, which streams within it) | 96 MiB |
| each live replay (one per user, two users now, PRJ-4): one open day, no prefetch | 2 × 160 MiB |
| **total** | **1,280 MiB** |

A1's `ChainDay` held a day's raw bytes whole (NIFTY's 442 to 585 MB), so one run with its prefetched day would have held about 1.2 GB; A3's `DayColumns` holds an index day's 10 to 14 columns in 90 to 131 MiB. The budget is checked where it is built: bytes per open day in A3's tests, the peak resident memory (`VmHWM`) of `ssp-app check run` at A7's evidence. Raising `max_builder_jobs` or `max_replays_per_user`, or a third user replaying at once, needs this table measured again first (rule 19), since the cap is never raised without the operator (rule 8).

Concurrency, counted per kind: a user has at most one running `builder_run`, `sweep` or `walk_forward` (`max_jobs_per_user`), the rest queued in order; across users at most two of those (`max_builder_jobs`); `analysis` jobs count only against `max_analysis_jobs` (two), never against a user's one; the system jobs (`transcode`, `registry_check`, no owner) run one at a time and count against no user; one live replay per user; none of them while the market is open (§3). The numbers are configuration (`SSP_MAX_*`, [data-model](data-model.md) §4), not code.

## 7. What changes in `release_manager/`

Phase 0 built it for one image and no database. The build extends it, and its README, `APP_GUIDE.md` and `paths.json` with it:

- `images`: `app`, `worker`, `feed`; each with its own acceptance run in the export (the log lines each prints when started unconfigured, uid not root);
- `database`: enabled, container `ssp-postgres`, dump before every deploy, `keep_dumps` as env_home's 14. The feed's role `ssp_feed` is made by `ssp-app` at start, idempotently: `CREATE ROLE ssp_feed LOGIN` (the user `SSP_FEED_DATABASE_URL` names: `ssp_feed` in production, a name of its own in each test, since roles are shared by the whole Postgres cluster) with the password in `SSP_FEED_DATABASE_URL`, `GRANT SELECT` on `risk_free_rates`, `market_sessions`, `lot_sizes` and `charge_rates` only, nothing else granted (§5);
- `paths.json`: in `data`, add `candles_root` (optional until tickvault writes candles, BAR-4) and `app_data` (`/srv/dev_stack/STRATEGY_SPACE/data`); no capture-folder path or mount is planned (FEED-3, FEED-4). This close changes no `paths.json` or release code;
- `health`: both `http://127.0.0.1:47450/health` and `http://127.0.0.1:47451/health`;
- `edge/nginx-strategy-space.conf`: done 2026-10-29: `location /api/feed/` to 47451 and server-sent events unbuffered on both; the unused `/ws/` block removed;
- compose: the four services, the internal network for Postgres (`ssp-feed` on it too), the mounts of §4 (the registry read-only at `/app/data/registry` in `ssp-feed`, no capture-folder mount), the store's mount moved from phase 0's `/data/cache` to `/data/store` (`SSP_CACHE_DIR=/data/store`), phase 0's named volume `ssp_app_data` dropped for the bind mount of `app_data` (nothing is deployed, so nothing migrates), `ssp-postgres` with `ssp_pg_data`, `SSP_DATABASE_URL` to `ssp-app` and `ssp-worker`, `SSP_FEED_DATABASE_URL` to `ssp-app` and `ssp-feed`, and the per-container caps of §6 in place of phase 0's single 4-core, 4 GiB cap. Deployment changes remain C3's;
- the placeholder: until the first deploy, `ssp-placeholder` (an unprivileged nginx, read-only, serving `release_manager/stacks/strategy_space/placeholder/` on `127.0.0.1:47450`) answers the hostname; the first deploy stops and removes it before `ssp-app` binds 47450, and `status.sh --diagnose` reports 47450 in use while it runs;
- the edge as it stands (2026-10-29): the tunnel rule and the DNS record are in place, the dashboard's Access application `strategy-space` exists (team domain `summer-wave-bff1`), the feed's waits for its first consumer, and the nginx site and the `cloudflared` restart are the operator's sudo steps ([manual](../../manual/containers-and-deployment.md));
- `APP_GUIDE.md`: the four containers, their mounts (the archive and the feed's registry, never a capture folder), the per-container caps of §6, the feed's read-only role, the market-hours hold and the `ssp-app check` runners.
- the export: since A0 the root `Cargo.toml` is a virtual workspace (its version in `[workspace.package]`) and the images are `docker/*.Dockerfile`, so `lib/version.sh` (a root `[package]`) and `ops_export.sh` (a root `Dockerfile` with `COPY migrations`, migrations embedded by `include_str!` under `src/`) stop the export until C3 points them at `[workspace.package]`, the three Dockerfiles and `sqlx::migrate!`;
- shellcheck: CI runs it with `-x -S error` from A0; at `-S warning` it reports 20 findings in these 17 scripts (shellcheck 0.11.0, 2026-10-29: SC2154 12, SC2034 6, SC2054 1, SC2043 1), which C3 fixes before raising CI's severity;

The operator's sudo is needed once, for `/srv/dev_stack/STRATEGY_SPACE/data` owned by uid 10001 ([manual](../../manual/containers-and-deployment.md)).

## 8. Environment variables

Every variable is in `config/env.example` and `release_manager/stacks/strategy_space/.env.example` (CI compares them). The existing ones stay; the build adds:

| Variable | Read by | Meaning |
| --- | --- | --- |
| `POSTGRES_USER`, `POSTGRES_PASSWORD`, `POSTGRES_DB` | postgres | the official image's first-start variables: the owner role and the database `strategy_space` |
| `SSP_DATABASE_URL` | app, worker | `postgres://<POSTGRES_USER>:<POSTGRES_PASSWORD>@ssp-postgres/strategy_space`: the owner role, which runs the migrations and creates `ssp_feed` |
| `SSP_FEED_DATABASE_URL` | app, feed | the feed's read-only role `ssp_feed` (§7): `ssp-app` sets the role's password from it, `ssp-feed` connects with it and reloads the risk-free rates, sessions, lot sizes and charge rates every minute. Already in both `.env.example` files |
| `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD`, `SSP_ADMIN_EMAIL` | app | the seeded admin (ACC-3); the password is hashed at first start and may then be removed from the `.env` |
| `SSP_ACCESS_TEAM_DOMAIN` | app, feed | `https://<team>.cloudflareaccess.com`: the issuer and the keys both verify against |
| `SSP_ACCESS_AUD` | app | the dashboard's Access application |
| `SSP_DEV_ACCESS_EMAIL` | app | local development and tests only: the Access email assumed when `SSP_REQUIRE_ACCESS=false` and `SSP_HTTP_ADDR` is a loopback address; ignored, and logged as ignored, otherwise ([accounts-and-access](accounts-and-access.md) §2) |
| `SSP_FEED_BIND` | feed | `0.0.0.0:47451` in compose and when unset (the container's port, so the image started with no configuration stays up, §2); a loopback address locally |
| `SSP_FEED_ACCESS_AUD` | feed | the feed's Access application |
| `SSP_CANDLES_DIR` | app, feed | `/data/candles`; empty until tickvault writes candles (BAR-4) |
| `SSP_APP_DATA_DIR` | app, worker | `/app/data` |
| `SSP_CACHE_BUDGET_GIB` | app | the store's budget at first start; the admin page changes it after (CACHE-3) |
| `SSP_MAX_JOBS_PER_USER`, `SSP_MAX_BUILDER_JOBS`, `SSP_MAX_ANALYSIS_JOBS`, `SSP_MAX_REPLAYS_PER_USER` | app, worker | §6; seed the `settings` table, which the admin page changes after |
| `SSP_MAX_TRIALS_PER_SWEEP`, `SSP_MAX_EVENTS_PER_RUN` | app, worker | caps on a sweep's size and a run's event log ([data-model](data-model.md) §4) |
| `SSP_SESSION_DAYS` | app | 7 (ACC-1) |
| `SSP_AUDIT_DAYS` | app | how long the audit log keeps sign-ins and admin actions |
| `SSP_REQUIRE_ACCESS` | app, feed | already in phase 0's `.env.example`: refuse every request without a valid Access JWT; true in production |
| `SSP_HTTP_ADDR`, `SSP_ARCHIVE_DIR`, `SSP_CACHE_DIR` | app (the archive also feed) | phase 0's: `0.0.0.0:47450` (also when unset), `/data/archive`, `/data/store`, set by compose |
| `SSP_HOME` | app | the app's home: the dashboard is served from `$SSP_HOME/ui/dist`; unset, `/app` (the image's; compose sets it); locally the repository's root |
| `SSP_WORKER_CPU_SECONDS`, `SSP_WORKER_MEMORY_MIB`, `SSP_WORKER_WALL_SECONDS` | worker | each analysis job's limits (PY-2) |

A service started without a variable it requires logs its `configuration incomplete` line naming the missing ones and stays up (§2); a variable that is set but malformed (an address or URL that does not parse, a database that refuses the connection or a migration) stops it with the error.

Phase 0's `SSP_ADMIN_EMAILS` is replaced by the three `SSP_ADMIN_*` variables above; A0 changed both `.env.example` files together, and CI keeps comparing them.

## 9. What this plan does not decide

Row 28 (schema-1 index days, whose strike axis tickvault found wrong on some days) was answered on 2026-11-03 (the market data library's SRC-7): such days stay `axis_untrusted` whole, left out of runs unless asked for, and no axis is rebuilt, as A1 built. Row 32 was answered on 2026-10-31: there is no live read (FEED-3, FEED-4). Rows 33 to 35 were answered on 2026-11-03 ([the engine's decisions](../../engine/decisions.md) SIM-6, SIM-7, SPEC-5): SPEC-5 is T6 as built; SIM-6/SIM-7 remain decided, not built, for ENGINE before its B4 close. No question is open; the next row is 36 (RULES.md rule 18).

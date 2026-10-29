# The architecture

**Status: decided 2026-10-29 by the operator's answers (PRJ-4 to PRJ-7, STK-3 to STK-7, ACC-1 to ACC-5, the engine's ENG-1 to ENG-8, PY-1, PY-2, ANA-6, ANA-7, the market data library's CACHE-2, BAR-2, BAR-4, FEED-1, FEED-3), the names and the split being the planning agent's build choices; revised the same day when the operator removed Python strategies, held backtesting during market hours and made results adjustable after a run. Nothing is built.** This is the backbone every other plan uses: the names of services, crates, modules, directories, ports and environment variables are fixed here, and a plan that needs another name adds it here first.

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
   /live (ro, feed)    broker candles      ro feed)    /app/data    │ results      │
   tickvault's files                                   (rw app,     └──────────────┘
                                                        worker)
```

`ssp-feed` also reaches `ssp-postgres` on the internal network, as the role `ssp_feed`, which can only read two tables (§5, §7).

| Container | Image | Language | Owns | Port (loopback) |
| --- | --- | --- | --- | --- |
| `ssp-app` | `ssp-app` | Rust (axum, tokio) | the dashboard (served from `/app/ui/dist`), accounts, sessions and sharing, the strategy store, the job queue and its market-hours hold (PRJ-6), builder runs, sweeps, single-day replays, the replay store's transcoder, per-run metrics and post-run adjustments (ANA-6), the admin pages | 47450 |
| `ssp-worker` | `ssp-worker` | Python 3.13 with the libraries of [analytics-plan](../../engine/next/analytics-plan.md) §11 | the analyses and their Plotly figure specifications, computed from stored results after every run, sweep, walk-forward and adjustment (PY-1, PY-2); it runs no user code | none |
| `ssp-feed` | `ssp-feed` | Rust (axum) | the market data API for the operator's other applications (FEED-1): archived days, and today's session from tickvault's live files (FEED-3); stateless and read-only. For the IV and Greeks of its chains it reads `risk_free_rates` and `market_sessions` through a read-only database role, `ssp_feed`, reloading them every minute | 47451 |
| `ssp-postgres` | `postgres:17-alpine` (pinned upstream) | | users, sessions, shares, strategies and their versions, runs, adjustments, jobs, the trial ledger, admin tables | none (internal network) |

Three images are built from this repository and shipped by `release_manager/` (`app.tar.gz`, `worker.tar.gz`, `feed.tar.gz`); Postgres is pulled on the VPS. Every container runs as uid 10001 (SRC-4), with a read-only root filesystem, `no-new-privileges` and every capability dropped, as env_home's `cbl-app` does.

## 2. The repository

```
Cargo.toml                      the workspace
crates/
  ssp-core/                     the engine: a library (ENG-6)
  ssp-app/                      binary `ssp-app`
  ssp-feed/                     binary `ssp-feed`
python/
  ssp_worker/                   the worker: the supervisor (claiming, leases, the market-hours check), the child,
                                the analyses and their Plotly figures ([analytics-worker](../../engine/next/analytics-worker.md) §4)
ui/                             React + Vite + TypeScript (STK-4)
migrations/                     Postgres schema, numbered SQL, embedded in ssp-app and applied at start
tests/
  core/  app/  feed/            Rust tests mirroring each crate's modules (RULES.md rule 12)
  python/                       pytest, mirroring python/
  fixtures/                     small synthetic archive days and expected outputs (never real data in git)
ui/tests/                       Vitest and Playwright
config/env.example              every variable, mirrored in release_manager's .env.example
release_manager/                as built in phase 0, extended in §7
docs/
```

No crate is built as a Python module: nothing in Python calls the engine, and the worker reads the Parquet files the engine wrote (ENG-6, PY-2).

### `ssp-core`'s modules

The names below are the ones every plan uses. Each is a directory of files of 200–400 lines (rule 14).

| Module | Holds | Plan |
| --- | --- | --- |
| `archive` | tickvault's framing, the index chain (schemas 1 and 2), the stock and index F&O matrices, `.pN` segments merged by timestamp, streaming zstd, validation that refuses a malformed frame; and a live, uncompressed file still being written, read up to its last complete frame (FEED-3) | [tickvault-archive](../../market_data/reference/tickvault-archive.md) |
| `registry` | the security-id registry: canonical keys, dense `u32` ids, append-only file, attributes; each day's record keeps tickvault's header rate as `tickvault_rate`, never used (ENG-8) | [security-id-plan](../../market_data/next/security-id-plan.md) |
| `store` | the columnar replay store: writer (transcode), reader (mmap, blocks), manifest, budget and eviction; the per-day market table (§4) written beside each transcode | [replay-store-plan](../../market_data/next/replay-store-plan.md) |
| `candles` | the broker candle reader, built against tickvault's real files once they exist (BAR-4: one file per day) | [candles-plan](../../market_data/next/candles-plan.md) |
| `calendar` | the days present per source, expiries (from each file's header), DTE, sessions from `market_sessions`, trading days from the data and, for today and later, from `exchange_holidays`; whether the market is open now (PRJ-6) | [simulator](../../engine/next/simulator.md) §2 |
| `clock` | the replay clock over a day's grid and across days, seek, speed, prefetch of the next day | [simulator](../../engine/next/simulator.md) §2, §7 |
| `view` | what a strategy may see at second *t*: the chain, quotes, the spot, derived bars, its positions; the look-ahead guard (rule 6) | [simulator](../../engine/next/simulator.md) §3 |
| `greeks` | Black-76 through the `blackscholes` crate, the forward from put-call parity, IV (ENG-7), with the admin's risk-free rate in force on the day (ENG-8) | [simulator](../../engine/next/simulator.md) §8 |
| `expr` | the expression language and its indicators, for the builder's conditions | [strategy-spec](../../engine/next/strategy-spec.md) §8 |
| `spec` | the builder's document types, validation and interpreter | [strategy-spec](../../engine/next/strategy-spec.md) |
| `sim` | orders, fills, spread slippage, positions, expiry settlement, P&L in paise | [simulator](../../engine/next/simulator.md) §4–§6 |
| `costs` | lot sizes and charges from the admin tables, by date and instrument kind (SIM-4) | [simulator](../../engine/next/simulator.md) §6 |
| `results` | the trade list, fills, daily P&L, equity curve and event log, written as Parquet | [data-model](data-model.md) §3 |
| `adjust` | a finished run's adjustments (ANA-6): the slippage percentage over its stored fills with their charges recomputed (SIM-3), the day filters over its stored days, the adjusted daily series and metrics | [analytics-plan](../../engine/next/analytics-plan.md), [simulator](../../engine/next/simulator.md) §5 |
| `metrics` | the per-run metrics computed in Rust at the end of every run and for every adjustment | [analytics-plan](../../engine/next/analytics-plan.md) §2 |
| `sweep` | parameter grids, walk-forward splits, the trial ledger (VAL-1) | [analytics-plan](../../engine/next/analytics-plan.md) §4 |
| `feed` | the queries the market data API answers, over the archive, the store and tickvault's live files, shared by `ssp-feed` and the dashboard's charts | [feed-api-plan](../../market_data/next/feed-api-plan.md) |
| `access` | verifying a Cloudflare Access JWT (signature against the team's keys, audience, issuer, expiry), with no web framework in it, so `ssp-app` and `ssp-feed` share one implementation | [accounts-and-access](accounts-and-access.md) §2, §6 |

`ssp-app` adds `http` (routes), `auth` (the app's own login and sessions, on top of `access`), `jobs` (the queue, its runner and the market-hours hold), `replay` (live sessions), `admin` and `db`, and the subcommands `ssp-app admin reset-password` and `ssp-app admin set-email`; `ssp-feed` adds its own `http`. Neither holds market logic: that is all `ssp-core`.

**Fixed names the plans share:** the session cookie `ssp_session` and the CSRF header `X-SSP-CSRF` ([accounts-and-access](accounts-and-access.md) §5); the job kinds `builder_run`, `sweep`, `walk_forward`, `analysis`, `transcode`, `registry_check` and the `NOTIFY` channel `ssp_jobs` ([data-model](data-model.md) §2); the job event reason `requeued_at_open` and the error code `market_open` (PRJ-6, [http-api](http-api.md)); the acceptance lines each image prints when started with no configuration: `ssp-app` `configuration incomplete` and `serving the dashboard from /app/ui/dist`, `ssp-feed` `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, `ssp-worker` `worker configuration incomplete` and `worker waiting for jobs`.

## 3. How work flows

**A run** (a backtest over a date range):

1. The dashboard posts a run: a strategy version, a date range, the data mode (ENG-3, ENG-4), the fill model (SIM-1) and the capital (ANA-7). The day filters and the slippage percentage are the version's own (its base view).
2. `ssp-app` validates it against the strategy's schema and writes a `jobs` row (`queued`). Nothing runs inside the HTTP request.
3. The run is claimed by `ssp-app`'s job runner from the `jobs` table (`SELECT … FOR UPDATE SKIP LOCKED`, woken by `LISTEN/NOTIFY`), so a crash leaves the job claimable again once its lease lapses. Nothing is claimed while the market is open (the hold, below).
4. The runner walks the days in order. Each day is opened from the store if it is built, else straight from the archive (the replay store plan §3), and the next day is prefetched on another thread. An intraday strategy trades every day its other rules allow, its filters set aside for the base view of step 6; a BTST or positional strategy applies its filters here (ANA-6).
5. Every second (or bar) the clock advances, the view is updated, the strategy decides, the simulator fills at *t + 1* and charges, and the results writer appends. The fills carry no percentage slippage (SIM-3).
6. At the end: the Parquet files are closed; `adjust` applies the **base view** (the version's own filters and slippage percentage, [simulator](../../engine/next/simulator.md) §10), `metrics` writes its metrics, and the view's tables are written to `analysis/base/view/`; the run is recorded as a trial; in the same transaction that marks the job `done`, an `analysis` job is queued for the worker (PY-2).
7. Progress (days done, P&L so far) is written to the job row at most once a second, and the dashboard reads it over server-sent events. A background run never sends frames (ENG-5).

**An adjustment** (ANA-6): `POST /api/v1/runs/{id}/adjustments` with new settings. `adjust` reads the run's stored fills and daily rows, applies the slippage percentage to every fill it covers (recomputing that fill's charges at the adjusted price) and the day filters to the days, answers with the recomputed metrics, writes the view's tables to `analysis/<adjustment_id>/view/`, records a trial in the family's ledger (VAL-1), and queues an `analysis` job. Settings the run already has reuse their adjustment and its analysis. It runs inside the request: a run's files are small (a target of under a second, measured in the build, rule 19), and the test is never run again.

**A replay** (one day, watched): `ssp-app` holds a session per user in memory with its clock; the browser drives it (play, pause, seek, speed 1x–60x) and receives a coalesced state at most three times a second over server-sent events (ENG-5). A strategy attached to a replay runs exactly as in a run.

**A sweep or a walk-forward** is one parent job and many trial jobs; every trial is recorded (VAL-1). Trials run on `ssp-app`'s thread pool, many at once. When it finishes, an `analysis` job follows. For an intraday strategy the day filters and the slippage percentage are not swept: they are adjustments of the trials' results.

**An analysis** is claimed by `ssp-worker`, which reads only the view Rust wrote and the per-day market table (§4), and writes `report.json`, `tables/`, `figures/` and `manifest.json` beside the view ([data-model](data-model.md) §3, [analytics-worker](../../engine/next/analytics-worker.md)). Its `jobs` row, not its folder, says whether it has finished. A user may also ask for another analysis (a comparison, other parameters, another seed).

**The market-hours hold** (PRJ-6). The job runners of `ssp-app` and `ssp-worker` claim nothing while the F&O session in force is open on a trading day: `calendar` answers from `market_sessions` (the open and the close in force on the date) and `exchange_holidays` (a weekday listed there is not a trading day; an empty table means every weekday is one). Jobs created then stay `queued`, and the API says when they will start (the close in force). At the open, a running job stops at its next check (a run between seconds, a sweep between trials, a walk-forward between folds, an analysis between steps), its partial output is removed, and it returns to `queued` with the reason `requeued_at_open`; a sweep's finished trials and a walk-forward's finished folds stay and are not run again. A replay with a strategy attached is refused while the session is open (`409 market_open`), and one already playing at the open stops with that error. Signing in, building strategies, reading results, applying adjustments (their analyses wait for the close), replaying a past day without a strategy and the market data API are not held. `GET /api/v1/market/status` reports the hold.

**Today in the feed** (FEED-3): `ssp-feed` reads tickvault's live raw file of the session being captured, mounted read-only at `/live`, up to its last complete frame, with the archive's decoder; a client may ask for data up to a time or follow new frames as they are written ([feed-api-plan](../../market_data/next/feed-api-plan.md)). Today's OHLC is row 27.

**The store** is built by `ssp-app`'s transcoder as `transcode` jobs: nightly, outside the market session (PRJ-6, DEP-6), on the admin's request, or behind the first replay of a day not yet stored (during the session that replay reads straight from the archive instead). Each transcode also writes the day's row of the per-day market table. `ssp-feed` only reads the store; `ssp-worker` never sees it.

## 4. Storage on the VPS

| Host path | In the containers | Mode | What |
| --- | --- | --- | --- |
| `/srv/data/DATA_DOWNLOADER/ARCHIVE` | `/data/archive` | ro, `ssp-app` and `ssp-feed` | tickvault's sessions (SRC-1, rule 4) |
| `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA` | `/live` | ro, `ssp-feed` only | tickvault's raw files of the session being captured (FEED-3): folders 755 and files 0644, owner uid 10001, so the mount needs no sudo |
| tickvault's candle root (BAR-4; proposed `/srv/data/DATA_DOWNLOADER/CANDLES`, one file per day) | `/data/candles` | ro, `ssp-app` and `ssp-feed` | the broker's candles (BAR-2); mounted once tickvault writes them |
| `/srv/backup/market_data_cache` | `/data/store` | rw `ssp-app`, ro `ssp-feed` | the replay store (CACHE-1 to CACHE-3) |
| `/srv/dev_stack/STRATEGY_SPACE/data` | `/app/data` | rw `ssp-app` and `ssp-worker` (the worker's only mount) | the registry, the per-day market table (`market/daily/<UNDERLYING>.parquet`, written by `transcode`), per-user results (Parquet), views and analysis output; on the SSD |
| named volume `ssp_postgres_data` | `/var/lib/postgresql/data` | `ssp-postgres` only | the database; dumped before every deploy (§7) |

`/app/data` is laid out per user (`users/<user_id>/runs/<run_id>/…`); the full layout is in [data-model](data-model.md) §3. The registry is `/app/data/registry/`, never in the evictable store (the security id plan §3).

## 5. Security in one pass

The full plan is [accounts-and-access](accounts-and-access.md).

- **People:** Cloudflare Access (Google, the team's emails) → nginx (loopback peers only) → `ssp-app`, which verifies the Access JWT (`Cf-Access-Jwt-Assertion`: signature against the team's keys, audience, expiry) and then its own session cookie, whose account must be bound to the same email (ACC-1). Passwords are Argon2id; sessions are server-side rows, cookie `HttpOnly; Secure; SameSite=Strict`; state-changing requests also need a CSRF header; failed logins are rate-limited per account and per address.
- **Ownership and sharing:** every user-owned row and file belongs to its owner; a result shared read-only with a named user, a copy of a strategy given to one, and the admin's read-only view of everyone's strategies and results (ACC-5) are the only ways across.
- **Applications:** Access with a service token on `/api/feed` (ACC-4) → nginx → `ssp-feed`, which verifies the Access JWT of the feed's own Access application. Its database role `ssp_feed` has `SELECT` on `risk_free_rates` and `market_sessions` and nothing else, so a fault in the feed can neither read users' data nor write anything.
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

Concurrency: one running job per user, the rest queued in order; across users, at most two builder jobs and two analysis jobs at once; one live replay per user; none of them while the market is open (§3). The numbers are configuration (`SSP_MAX_*`, [data-model](data-model.md) §4), not code.

## 7. What changes in `release_manager/`

Phase 0 built it for one image and no database. The build extends it, and its README, `APP_GUIDE.md` and `paths.json` with it:

- `images`: `app`, `worker`, `feed`; each with its own acceptance run in the export (the log lines each prints when started unconfigured, uid not root);
- `database`: enabled, container `ssp-postgres`, dump before every deploy, `keep_dumps` as env_home's 14. The feed's role `ssp_feed` is made by `ssp-app` at start, idempotently: `CREATE ROLE ssp_feed LOGIN` with the password in `SSP_FEED_DATABASE_URL`, `GRANT SELECT` on `risk_free_rates` and `market_sessions` only, nothing else granted;
- `paths.json`: in `data`, add `candles_root` (optional until tickvault writes candles, BAR-4), `live_root` (`/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA`, read-only, FEED-3) and `app_data` (`/srv/dev_stack/STRATEGY_SPACE/data`); paths validation, provisioning and the diagnosis check `live_root` exists and is readable as uid 10001, and never write to it. The store also holds a rebuildable index of candle headers, `/data/store/candles-index/` ([candles-plan](../../market_data/next/candles-plan.md) §4);
- `health`: both `http://127.0.0.1:47450/health` and `http://127.0.0.1:47451/health`;
- `edge/nginx-strategy-space.conf`: a `location /api/feed/` to 47451, server-sent events unbuffered on `/api/` of the app and on the feed's streams;
- compose: the four services, the internal network for Postgres (`ssp-feed` on it too), the mounts of §4 (among them `live_root` read-only at `/live` in `ssp-feed` only, with `SSP_LIVE_DIR=/live`), `SSP_FEED_DATABASE_URL` passed to `ssp-app` and `ssp-feed`, and the caps of §6;
- `APP_GUIDE.md`: the four containers, their mounts (the live folder among them), the feed's read-only role and the market-hours hold.

The operator's sudo is needed once, for `/srv/dev_stack/STRATEGY_SPACE/data` owned by uid 10001 ([manual](../../manual/containers-and-deployment.md)).

## 8. Environment variables

Every variable is in `config/env.example` and `release_manager/stacks/strategy_space/.env.example` (CI compares them). The existing ones stay; the build adds:

| Variable | Read by | Meaning |
| --- | --- | --- |
| `SSP_DATABASE_URL` or `POSTGRES_*` | app, worker | the database |
| `SSP_FEED_DATABASE_URL` | app, feed | the feed's read-only role `ssp_feed` (§7): `ssp-app` sets the role's password from it, `ssp-feed` connects with it and reloads the risk-free rates and sessions every minute. Already in both `.env.example` files |
| `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD`, `SSP_ADMIN_EMAIL` | app | the seeded admin (ACC-3); the password is hashed at first start and may then be removed from the `.env` |
| `SSP_ACCESS_TEAM_DOMAIN`, `SSP_ACCESS_AUD` | app | the dashboard's Access application |
| `SSP_FEED_ACCESS_AUD` | feed | the feed's Access application |
| `SSP_LIVE_DIR` | feed | `/live`, tickvault's live raw files (FEED-3); empty means archived days only. Set by compose; already in both `.env.example` files |
| `SSP_CANDLES_DIR` | app, feed | `/data/candles`; empty until tickvault writes candles (BAR-4) |
| `SSP_APP_DATA_DIR` | app, worker | `/app/data` |
| `SSP_CACHE_BUDGET_GIB` | app | the store's budget at first start; the admin page changes it after (CACHE-3) |
| `SSP_MAX_JOBS_PER_USER`, `SSP_MAX_BUILDER_JOBS`, `SSP_MAX_ANALYSIS_JOBS`, `SSP_MAX_REPLAYS_PER_USER` | app, worker | §6; seed the `settings` table, which the admin page changes after |
| `SSP_MAX_TRIALS_PER_SWEEP`, `SSP_MAX_EVENTS_PER_RUN` | app, worker | caps on a sweep's size and a run's event log ([data-model](data-model.md) §4) |
| `SSP_SESSION_DAYS` | app | 7 (ACC-1) |
| `SSP_AUDIT_DAYS` | app | how long the audit log keeps sign-ins and admin actions |
| `SSP_REQUIRE_ACCESS` | app, feed | already in phase 0's `.env.example`: refuse every request without a valid Access JWT; true in production |
| `SSP_WORKER_CPU_SECONDS`, `SSP_WORKER_MEMORY_MIB`, `SSP_WORKER_WALL_SECONDS` | worker | each analysis job's limits (PY-2) |

Phase 0's `SSP_ADMIN_EMAILS` is replaced by the three `SSP_ADMIN_*` variables above; the build changes both `.env.example` files together in A0, and CI keeps comparing them.

## 9. What this plan does not decide

The slippage report's reference price (row 23), the clock time to expiry is measured on (row 24), whether the slippage percentage covers exits (row 26) and today's OHLC in the feed (row 27); the repository's visibility (row 1) touches only the edge templates. Each is built behind configuration with its conservative reading, as its row says.

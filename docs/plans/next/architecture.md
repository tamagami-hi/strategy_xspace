# The architecture

**Status: decided 2026-10-29 by the operator's answers (PRJ-4, PRJ-5, STK-3 to STK-7, ACC-1 to ACC-4, the engine's ENG-1 to ENG-7, the market data library's CACHE-2, BAR-2, FEED-1), the names and the split being the planning agent's build choices. Nothing is built.** This is the backbone every other plan uses: the names of services, crates, modules, directories, ports and environment variables are fixed here, and a plan that needs another name adds it here first.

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
        └─────┬─────┘                      │ builder runs,  │              │ jobs, results
              │                            │ replays, store │       ┌──────┴───────┐
              │                            └───────┬────────┘       │  ssp-worker  │
              │                                    │                │ Python + ssp │
              ▼                                    ▼                │ module; one  │
   /data/archive (ro)  /data/candles (ro)  /data/store (rw app,     │ process per  │
   tickvault's .bin.zst  broker candles     ro others)  /app/data   │ job          │
                                                        (rw app,    └──────────────┘
                                                         worker)
```

| Container | Image | Language | Owns | Port (loopback) |
| --- | --- | --- | --- | --- |
| `ssp-app` | `ssp-app` | Rust (axum, tokio) | the dashboard (served from `/app/ui/dist`), accounts and sessions, the strategy store, the job queue, builder runs, sweeps, single-day replays, the replay store's transcoder, per-run metrics, the admin pages | 47450 |
| `ssp-worker` | `ssp-worker` | Python 3.13 with the `ssp` module | Python strategy runs and the on-demand analytics (validation, Monte Carlo, regimes), each job in a child process of its own | none |
| `ssp-feed` | `ssp-feed` | Rust (axum) | the market data API for the operator's other applications (FEED-1), stateless and read-only | 47451 |
| `ssp-postgres` | `postgres:17-alpine` (pinned upstream) | | users, sessions, strategies and their versions, runs, jobs, trials' metadata, admin tables | none (internal network) |

Three images are built from this repository and shipped by `release_manager/` (`app.tar.gz`, `worker.tar.gz`, `feed.tar.gz`); Postgres is pulled on the VPS. Every container runs as uid 10001 (SRC-4), with a read-only root filesystem, `no-new-privileges` and every capability dropped, as env_home's `cbl-app` does.

## 2. The repository

```
Cargo.toml                      the workspace
crates/
  ssp-core/                     the engine: a library (ENG-6)
  ssp-app/                      binary `ssp-app`
  ssp-feed/                     binary `ssp-feed`
  ssp-py/                       the Python module `ssp` (PyO3, built with maturin)
python/
  ssp_sdk/                      the Python half of the SDK: the Strategy base class, types, helpers
  ssp_worker/                   the worker: job claiming, the child-process runner, limits
  ssp_analytics/                the analyses and their Plotly figure builders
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

### `ssp-core`'s modules

The names below are the ones every plan uses. Each is a directory of files of 200–400 lines (rule 14).

| Module | Holds | Plan |
| --- | --- | --- |
| `archive` | tickvault's framing, the index chain (schemas 1 and 2), the stock and index F&O matrices, `.pN` segments merged by timestamp, streaming zstd, validation that refuses a malformed frame | [tickvault-archive](../../market_data/reference/tickvault-archive.md) |
| `registry` | the security-id registry: canonical keys, dense `u32` ids, append-only file, attributes | [security-id-plan](../../market_data/next/security-id-plan.md) |
| `store` | the columnar replay store: writer (transcode), reader (mmap, blocks), manifest, budget and eviction | [replay-store-plan](../../market_data/next/replay-store-plan.md) |
| `candles` | the broker candle reader, against the contract of row 18 | [candles-plan](../../market_data/next/candles-plan.md) |
| `calendar` | the days present per source, expiries, DTE, sessions, holidays as the data shows them | [simulator](../../engine/next/simulator.md) §2 |
| `clock` | the replay clock over a day's grid and across days, seek, speed, prefetch of the next day | [simulator](../../engine/next/simulator.md) §2, §7 |
| `view` | what a strategy may see at second *t*: the chain, quotes, the spot, derived bars, its positions; the look-ahead guard (rule 6) | [simulator](../../engine/next/simulator.md) §3 |
| `greeks` | Black-76 through the `blackscholes` crate, the forward from put-call parity, IV (ENG-7) | [simulator](../../engine/next/simulator.md) §8 |
| `expr` | the expression language and its indicators, for the builder's conditions | [strategy-spec](../../engine/next/strategy-spec.md) §8 |
| `spec` | the builder's document types, validation and interpreter | [strategy-spec](../../engine/next/strategy-spec.md) |
| `sim` | orders, fills, slippage, positions, expiry settlement, P&L in paise | [simulator](../../engine/next/simulator.md) §4–§6 |
| `costs` | lot sizes and charges from the admin tables, by date and instrument kind (SIM-4) | [simulator](../../engine/next/simulator.md) §6 |
| `results` | the trade list, fills, daily P&L, equity curve and event log, written as Parquet | [data-model](data-model.md) §3 |
| `metrics` | the per-run metrics computed in Rust at the end of every run | [analytics-plan](../../engine/next/analytics-plan.md) §2 |
| `sweep` | parameter grids, walk-forward splits, the trial registry (VAL-1) | [analytics-plan](../../engine/next/analytics-plan.md) §4 |
| `feed` | the queries the market data API answers, shared by `ssp-feed` and the dashboard's charts | [feed-api-plan](../../market_data/next/feed-api-plan.md) |
| `access` | verifying a Cloudflare Access JWT (signature against the team's keys, audience, issuer, expiry), with no web framework in it, so `ssp-app` and `ssp-feed` share one implementation | [accounts-and-access](accounts-and-access.md) §2, §6 |

`ssp-app` adds `http` (routes), `auth` (the app's own login and sessions, on top of `access`), `jobs`, `replay` (live sessions), `admin` and `db`, and the subcommands `ssp-app admin reset-password` and `ssp-app admin set-email`; `ssp-feed` adds its own `http`. Neither holds market logic: that is all `ssp-core`.

**Fixed names the plans share:** the session cookie `ssp_session` and the CSRF header `X-SSP-CSRF` ([accounts-and-access](accounts-and-access.md) §5); the job kinds `builder_run`, `python_run`, `sweep`, `walk_forward`, `analysis`, `transcode`, `registry_check` and the `NOTIFY` channel `ssp_jobs` ([data-model](data-model.md) §2); the acceptance lines each image prints when started with no configuration: `ssp-app` `configuration incomplete` and `serving the dashboard from /app/ui/dist`, `ssp-feed` `feed configuration incomplete` and `serving the market data API on 0.0.0.0:47451`, `ssp-worker` `worker configuration incomplete` and `worker waiting for jobs`.

## 3. How work flows

**A run** (a backtest over a date range):

1. The dashboard posts a run: a strategy version, a date range, the data mode (ENG-3, ENG-4), the fill model (SIM-1), the capital (row 20) and filters.
2. `ssp-app` validates it against the strategy's schema and writes a `jobs` row (`queued`). Nothing runs inside the HTTP request.
3. A builder run is claimed by `ssp-app`'s job runner; a Python run by `ssp-worker`. Both claim from the same table (`SELECT … FOR UPDATE SKIP LOCKED`, woken by `LISTEN/NOTIFY`), so a crash leaves the job claimable again once its lease lapses.
4. The runner walks the days in order. Each day is opened from the store if it is built, else straight from the archive (the replay store plan §3), and the next day is prefetched on another thread.
5. Every second (or bar) the clock advances, the view is updated, the strategy decides, the simulator fills at *t + 1* and charges, and the results writer appends.
6. At the end: the Parquet files are closed, the per-run metrics are written, the job is `done`, and an analytics job is queued for the Python worker if the user asked for one.
7. Progress (days done, P&L so far) is written to the job row at most once a second, and the dashboard reads it over server-sent events. A background run never sends frames (ENG-5).

**A replay** (one day, watched): `ssp-app` holds a session per user in memory with its clock; the browser drives it (play, pause, seek, speed 1x–60x) and receives a coalesced state at most three times a second over server-sent events (ENG-5). A strategy attached to a replay runs exactly as in a run.

**A sweep or a walk-forward** is one parent job and many trial jobs; every trial is recorded (VAL-1). Builder trials run on `ssp-app`'s thread pool, many at once; Python trials run on the worker, one process each.

**The store** is built by `ssp-app`'s transcoder: by a nightly job outside 09:00–15:45 IST (DEP-6), on the admin's request, or behind the first replay of a day not yet stored. `ssp-feed` and `ssp-worker` only read it.

## 4. Storage on the VPS

| Host path | In the containers | Mode | What |
| --- | --- | --- | --- |
| `/srv/data/DATA_DOWNLOADER/ARCHIVE` | `/data/archive` | ro, all three | tickvault's sessions (SRC-1, rule 4) |
| tickvault's candle root (row 18; proposed `/srv/data/DATA_DOWNLOADER/CANDLES`) | `/data/candles` | ro, all three | the broker's candles (BAR-2); mounted once tickvault writes them |
| `/srv/backup/market_data_cache` | `/data/store` | rw `ssp-app`, ro the others | the replay store (CACHE-1 to CACHE-3) |
| `/srv/dev_stack/STRATEGY_SPACE/data` | `/app/data` | rw `ssp-app` and `ssp-worker` | the registry, per-user results (Parquet), analytics output, Python strategy sources; on the SSD |
| named volume `ssp_postgres_data` | `/var/lib/postgresql/data` | `ssp-postgres` only | the database; dumped before every deploy (§7) |

`/app/data` is laid out per user (`users/<user_id>/runs/<run_id>/…`); the full layout is in [data-model](data-model.md) §3. The registry is `/app/data/registry/`, never in the evictable store (the security id plan §3).

## 5. Security in one pass

The full plan is [accounts-and-access](accounts-and-access.md).

- **People:** Cloudflare Access (Google, the team's emails) → nginx (loopback peers only) → `ssp-app`, which verifies the Access JWT (`Cf-Access-Jwt-Assertion`: signature against the team's keys, audience, expiry) and then its own session cookie, whose account must be bound to the same email (ACC-1). Passwords are Argon2id; sessions are server-side rows, cookie `HttpOnly; Secure; SameSite=Strict`; state-changing requests also need a CSRF header; failed logins are rate-limited per account and per address.
- **Applications:** Access with a service token on `/api/feed` (ACC-4) → nginx → `ssp-feed`, which verifies the Access JWT of the feed's own Access application.
- **Python code:** each job a child process with resource limits, a scrubbed environment (no database credentials), the data read-only and only its own job directory writable (PY-2); stronger isolation before outside users (row 22).
- **No order path anywhere** (rule 1): no crate depends on a broker client.

## 6. Resources

DEP-6 caps the stack at 4 cores and 4 GiB. The split, to be measured and adjusted by the build (rule 19), never raised without the operator (rule 8):

| Container | CPUs | Memory | Why |
| --- | --- | --- | --- |
| `ssp-app` | 1.5 | 1.25 GiB | builder runs, sweeps on a thread pool, transcodes, replays |
| `ssp-worker` | 1.5 | 2 GiB | Python children (numpy, statsmodels); two at a time |
| `ssp-feed` | 0.5 | 256 MiB | stateless reads |
| `ssp-postgres` | 0.5 | 512 MiB | small tables; the bulk is Parquet |

Concurrency: one running job per user, the rest queued in order; across users, at most two builder jobs and two Python jobs at once; one live replay per user. The numbers are configuration (`SSP_MAX_*`, [data-model](data-model.md) §4), not code.

## 7. What changes in `release_manager/`

Phase 0 built it for one image and no database. The build extends it, and its README, `APP_GUIDE.md` and `paths.json` with it:

- `images`: `app`, `worker`, `feed`; each with its own acceptance run in the export (the log lines each prints when started unconfigured, uid not root);
- `database`: enabled, container `ssp-postgres`, dump before every deploy, `keep_dumps` as env_home's 14;
- `data`: add `candles_root` (optional until row 18), `app_data` (`/srv/dev_stack/STRATEGY_SPACE/data`); the store also holds a rebuildable index of candle headers, `/data/store/candles-index/` ([candles-plan](../../market_data/next/candles-plan.md) §4);
- `health`: both `http://127.0.0.1:47450/health` and `http://127.0.0.1:47451/health`;
- `edge/nginx-strategy-space.conf`: a `location /api/feed/` to 47451, server-sent events unbuffered on `/api/` of the app;
- compose: the four services, the internal network for Postgres, the mounts of §4 and the caps of §6.

The operator's sudo is needed once, for `/srv/dev_stack/STRATEGY_SPACE/data` owned by uid 10001 ([manual](../../manual/containers-and-deployment.md)).

## 8. Environment variables

Every variable is in `config/env.example` and `release_manager/stacks/strategy_space/.env.example` (CI compares them). The existing ones stay; the build adds:

| Variable | Read by | Meaning |
| --- | --- | --- |
| `SSP_DATABASE_URL` or `POSTGRES_*` | app, worker | the database (the worker's supervisor only, never its children) |
| `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD`, `SSP_ADMIN_EMAIL` | app | the seeded admin (ACC-3); the password is hashed at first start and may then be removed from the `.env` |
| `SSP_ACCESS_TEAM_DOMAIN`, `SSP_ACCESS_AUD` | app | the dashboard's Access application |
| `SSP_FEED_ACCESS_AUD` | feed | the feed's Access application |
| `SSP_CANDLES_DIR` | all | `/data/candles`; empty until row 18 |
| `SSP_APP_DATA_DIR` | app, worker | `/app/data` |
| `SSP_CACHE_BUDGET_GIB` | app | the store's budget at first start; the admin page changes it after (CACHE-3) |
| `SSP_MAX_JOBS_PER_USER`, `SSP_MAX_BUILDER_JOBS`, `SSP_MAX_PYTHON_JOBS`, `SSP_MAX_REPLAYS_PER_USER` | app, worker | §6; seed the `settings` table, which the admin page changes after |
| `SSP_MAX_TRIALS_PER_SWEEP`, `SSP_MAX_EVENTS_PER_RUN` | app, worker | caps on a sweep's size and a run's event log ([data-model](data-model.md) §4) |
| `SSP_SESSION_DAYS` | app | 7 (ACC-1) |
| `SSP_AUDIT_DAYS` | app | how long the audit log keeps sign-ins and admin actions |
| `SSP_REQUIRE_ACCESS` | app, feed | already in phase 0's `.env.example`: refuse every request without a valid Access JWT; true in production |
| `SSP_WORKER_CPU_SECONDS`, `SSP_WORKER_MEMORY_MIB`, `SSP_WORKER_WALL_SECONDS` | worker | each child's limits (PY-2) |

Phase 0's `SSP_ADMIN_EMAILS` is replaced by the three `SSP_ADMIN_*` variables above; the build changes both `.env.example` files together in A0, and CI keeps comparing them.

## 9. What this plan does not decide

The candle layout (row 18), today's data in the feed (row 19), the capital base (row 20), sharing (row 21), the sandbox for outsiders (row 22), the slippage reference (row 23) and the first strategy (row 8). Each is built behind configuration with its conservative reading, as its row says.

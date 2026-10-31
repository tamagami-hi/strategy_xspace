# The platform: build log

What was built in the platform, newest last. Each section: what was built, what was verified (numbers), what was decided, and what was corrected. The market data library's log is [its own](../market_data/build-log.md).

## P0. Foundations, 2026-10-28

**Asked by the operator:** a new repository for a backtesting platform on the Indian market, its structure, docs and release manager first, decisions recorded before any implementation (PRJ-3).

- **Explored:** env_home's `release_manager/` and its README and decisions; blackbox_trage's README, CLAUDE.md and docs tree; tickvault's storage specification and writer (`market_data_dwndr` `5f62a2f`); the VPS, read-only over `ssh beonedge` ([the survey](../market_data/reports/2026-10-28/archive-survey.md)).
- **Built:**
  - [RULES.md](../../RULES.md): 21 rules distilled from env_home's 17 and blackbox_trage's 18, each citing its source, with three of this project's own (the archive is read-only, unknown stays unknown, no look-ahead); the authority order, context, docs and verification. README.md is the project's page for GitHub readers (DOC-2), CLAUDE.md the agents' summary.
  - `docs/` in blackbox_trage's grouped layout (DOC-1): the platform's decisions (18 rows), questions (rows 1 to 8), this log and the plan; the market data library with its decisions (9 rows), questions (rows 9 to 17), the format reference, the survey and two proposals; the strategies' front page; the deployment manual.
  - `release_manager/`, ported from env_home: the `cbl` prefix renamed `ssp`, the stack `strategy_space` on port 47450, the login sidecar removed, the database dump kept but off, and a `data` section in `paths.json` (the archive read-only, the cache, uid 10001) that paths validation, provisioning, the dashboard, the diagnosis and the VPS-side deploy and rollback all check; compose takes its mounts and uid from the contract through the deploy script.
  - `.github/workflows/ci.yml`, `.gitignore`, `config/env.example`.
- **Verified:** `bash -n` on all 17 scripts; the contract validates (`status.sh --do validate`); four broken copies of it are refused (nested archive and cache, uid 0, a space in a path, a missing cache root); `status.sh --diagnose` against the VPS reports 502 archive files, the free port, an active `cloudflared`, and exactly the three directories that need the operator's sudo and the missing `.env`.
- **Measured** (the survey): decompression 1.7–2.3 GB/s on one core; the backup disk 98–193 MB/s; so a raw cache would be slower than the archive (row 9).
- **Corrected:** the operator's "the data is saved in `/srv/data/`" is, precisely, `/srv/data/DATA_DOWNLOADER/ARCHIVE`, unreadable by the `beonedge` user (uid 10001, mode 0600), which is why the container runs as 10001 (SRC-4).
- **Not done:** nothing deployed; no remote (row 5); `shellcheck` was not available on the machine, so only `bash -n` ran.

## P0a. The VPS provisioned, 2026-10-28

- **The operator** made the three directories with sudo ([manual](../manual/containers-and-deployment.md) step 0): `/srv/dev_stack/STRATEGY_SPACE` and `/srv/backup/STRATEGY_SPACE` as `beonedge` 750, `/srv/backup/market_data_cache` as uid 10001 750. A second run of the cache command changed nothing, as `install -d` should.
- **`status.sh --do provision`** created the stack directory, `images/`, the backup tree (`backup/rollback/images`, `logs/deploy`, `logs/app`) and staged `.env.example`; it found the archive and the cache owned by uid 10001.
- **Verified:** `status.sh --diagnose` passes every check but one: the `.env` is not placed (the operator's, after Access is configured). `cloudflared` active, 1.7 T free on the cache's disk, 502 archive files.

## P0b. The remote, 2026-10-28

- **The operator** named the repository `strategy_xspace` and asked for it on GitHub under the account `gh` is signed in as, with the local folder renamed to match (row 5, now REL-4).
- **Built:** `tamagami-hi/strategy_xspace`, created **private** with `gh repo create`: the conservative reading of row 1, which stays open, because `strategyspace.beonedge.in` is in the docs and the edge templates. `main` tracks `origin/main`; the folder moved from `~/PROJECTS/stream_and_test` to `~/PROJECTS/strategy_xspace`.
- **Unchanged on purpose:** the stack's names (`strategy_space`, `ssp-*`, `/srv/dev_stack/STRATEGY_SPACE`) and the hostname. The VPS is already provisioned under them, and the operator renamed only the repository and the folder.
- **Corrected:** the tunnel template's comment named the old folder.

## P0c. The plans, 2026-10-29

**Asked by the operator:** solidify the structure and the plans so a coding agent can build the whole application in one pass; research the analytics properly; no building, only context, evidence, plans and documents, committed (PRJ-5, DOC-4).

- **Explored:** algo_engine's backtest (`backend_engine/src/backtest/`, `risk_engine/` with its `StrikeCriteria` and risk settings, the `frontend_stack` builder and back-testing components); AlgoTest's documented features (re-entry kinds, simple and overall momentum, lazy legs, range breakouts, overall MTM controls, LTP against candle-close checks, signals); tickvault's historical design (`docs/40-historical/historical-data.md`: Kite candles in the live `.bin` schema, no timeframe in the path, bid and ask as `0`); tickvault's option selection (one nearest expiry per index per day); the `blackscholes` crate (0.24.0: `f32` inputs, `q`, `calc_rational_iv` in `f64`, last release 2023-09).
- **Decided by the operator** (recorded in all three groups the same day): the platform is multi-user (PRJ-4); strategies are written in the app, in a visual builder and in Python, one simulator (ENG-1, ENG-2), with algo_engine's strike selection and the chain pick (SPEC-1); per-second or OHLC per run (ENG-3); background runs and a 1x–60x replay updated at most three times a second (ENG-5); OHLC from tickvault's broker downloads, not from the seconds (BAR-2, replacing BAR-1); the market data API as a separate service (FEED-1, replacing STRM-1); the columnar store with an admin budget (CACHE-2, CACHE-3); Google then the app's login, admin-created accounts, the admin from the `.env` (ACC-1 to ACC-3); fills at the next second's touch, the difference reported as slippage, a per-strategy slippage percentage (SIM-1 to SIM-3); admin tables for lot sizes and charges (SIM-4); Greeks with `blackscholes` (ENG-7); and the recommendations accepted as a whole (STK-4, STK-5, DEP-6, REP-2, SID-2, SRC-5, SRC-6, BAR-3). Rows 2–7 and 9–17 answered; rows 18–25 opened.
- **Researched** (three agents, each a reference with its sources): [validation and overfitting](../engine/reference/validation-and-overfitting.md), [returns, risk, volatility and regimes](../engine/reference/return-risk-and-regime-analytics.md), [Indian market costs and contracts](reference/indian-market-costs-and-contracts.md).
- **Planned:** [architecture](next/architecture.md), [build order](next/build-order.md), [accounts and access](next/accounts-and-access.md), [data model](next/data-model.md), [HTTP API](next/http-api.md), [dashboard](next/dashboard.md); the engine's [strategy spec](../engine/next/strategy-spec.md), [simulator](../engine/next/simulator.md), Python strategies (withdrawn in P0d; its successor is [analytics-worker](../engine/next/analytics-worker.md)), [analytics](../engine/next/analytics-plan.md); the market data library's [candles](../market_data/next/candles-plan.md) and [feed API](../market_data/next/feed-api-plan.md) plans, and its replay store and security-id plans brought to their decisions. The phases 1–7 of 2026-10-28 are replaced by the build order's stages.
- **Corrected:** README.md, the market data front page and the replay store plan said OHLC bars would be built from the 1-second grid (the operator: they come from tickvault). DEP-3's Access policy cannot be the reusable **only me**, which also guards the broker login and the console; the dashboard gets a team policy of its own. The research found what the earlier docs assumed: STT on options rose to 0.15% of premium and on futures to 0.05% from 2026-04-01; F&O trades until 15:40 since 2026-08-03 with expiry settlement from a closing auction; so charges, the session window and the expiry instant are all date-effective, never constants.
- **Not done:** no code (PRJ-5); `/srv/dev_stack/STRATEGY_SPACE/data` not made (the operator's sudo); the edge not configured.

## P0d. The operator's answers, 2026-10-29

**Asked by the operator:** the open questions explained in detail, then answered: rows 8, 18 to 22 and 25, and, for row 24, a request to check what the `.bin` files hold.

- **Checked:**
  - **tickvault's headers** (`docs/20-data-and-storage/bin-structure-spec.md` in `market_data_dwndr`): every index chain file's header carries `expiry_date`, one expiry per file, and every frame carries India VIX (×100). The plans already take the expiry date and DTE from the header. The files hold neither the time of day a contract expires nor a clock convention, so row 24 stays open.
  - **tickvault's rate** (`backend/app/kite/external_rate.py`, `backend/app/session_service.py`): the Calspread endpoint answers in percent and tickvault stores a decimal; when the endpoint fails, it uses the `.env`'s `RISK_FREE_RATE`, then the last stored rate. ENG-8 sets this aside.
  - **The VPS, read-only, 2026-10-29 11:12 IST** (`ssh beonedge ls -la …`): tickvault's live files are under `/srv/dev_stack/DATA_DOWNLOADER/MARKET_DATA/`, not under `/srv/data/`. Today's `INDICES/NIFTY/2026-10-29.bin` was 178,897,565 bytes, owner uid 10001, mode 0644, in folders of mode 755.
- **Decided by the operator** (recorded in each group the same day):
  - **No user writes Python.** Strategies are written only in the builder; Python prepares the analytics and charts from a run's trades after the Rust engine has executed them (the engine's ENG-2, PY-1; row 22).
  - **No backtesting while the market is open** (PRJ-6). The market data API serves and streams today's session on request (the market data library's FEED-3; row 19).
  - **Candles** follow the proposed contract, stored date-wise, one file per day; nothing reads them until tickvault has written them (BAR-4; row 18).
  - **Entry at an exact time or within a range, and the exit time,** are fields of each strategy (SPEC-4). The straddle stays the first proof (PRJ-7; row 8).
  - **The slippage percentage** is of each traded leg's premium, applied after the run; **the VIX condition** is adjustable after the run; neither needs the test run again (SIM-3, ANA-6).
  - **Capital** is entered per run; return on margin is a later feature (ANA-7; row 20).
  - **The risk-free rate** is the RBI repo rate, entered by the admin, with a weekly reminder (ENG-8; row 25).
  - **Sharing:** results read-only, strategies as copies, and the admin sees every user's work (ACC-5; row 21).
- **Build choices recorded with them:**
  - With no Python strategies, `ssp-core` is no longer built as a Python module (ENG-6).
  - An `analysis` job follows every run on its own (PY-2).
  - The DTE, weekday, excluded-date and regime filters are adjustable after the run like VIX. This holds for intraday strategies only, and each applied setting is recorded as a trial (ANA-6).
  - The market-hours rule's scope: every job kind, and replays with a strategy attached. A job still running at the open is requeued.
- **Replaced:** ENG-2, ENG-6, SIM-3, PY-1, PY-2, STK-3, STK-7, each with its reason in its group's "Replaced".
- **Opened:** row 26 (does the slippage percentage apply to exits?) and row 27 (today's OHLC in the market data API). Still open: rows 1, 23, 24.
- **Replanned** (three agents, one per group, on names fixed beforehand):
  - **The engine:** `python-strategies.md` became [analytics-worker](../engine/next/analytics-worker.md). The [simulator](../engine/next/simulator.md), [strategy spec](../engine/next/strategy-spec.md) and its [examples](../engine/next/strategy-spec-examples.md), and [analytics](../engine/next/analytics-plan.md) were updated.
  - **The platform:** [architecture](next/architecture.md), [data model](next/data-model.md), [HTTP API](next/http-api.md), [dashboard](next/dashboard.md), [accounts and access](next/accounts-and-access.md), [build order](next/build-order.md), the [map](strategy-space-plan.md) and the [deployment manual](../manual/containers-and-deployment.md).
  - **The market data library:** the [market data API](../market_data/next/feed-api-plan.md), [candles](../market_data/next/candles-plan.md), [replay store](../market_data/next/replay-store-plan.md) and [security id](../market_data/next/security-id-plan.md) plans.
  - **Elsewhere:** the front pages and both `.env.example` files, which gained `SSP_LIVE_DIR` and `SSP_FEED_DATABASE_URL`.
- **Verified:** every relative link in the Markdown files resolves; `status.sh --do validate` passes.
- **Not done:** no code (PRJ-5); the operator's `.env`, the data folder and the edge are as P0c left them.

## P0e. The last answers, 2026-10-29

**Answered by the operator:** rows 23, 24, 26, 27 and 1. No question row is open; the next is 28.

- **Checked** (tickvault's `bin-structure-spec.md` §3–4, as the operator asked): every frame begins with `timestamp_unix_ms`, the moment the snapshot was taken, to the millisecond, then `sequence`. An index chain frame then holds `spot_price`, `vix` and 15 L1 columns per side (`ltp`, `oi`, `volume`, `buy_quantity`, `sell_quantity`, `bid`, `bid_qty`, `ask`, `ask_qty`, `oi_day_high`, `oi_day_low`, `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close`) on the frame's own strike axis. No column holds a per-strike time of last trade, and no file holds an expiry's time of day.
- **Decided:**
  - **Slippage is measured from the decision second's LTP** (SIM-2; row 23).
  - **DTE is calendar days,** the header's `expiry_date` minus the date, so a weekly cycle runs from DTE 6 to 0. Time to expiry for Greeks is calendar time from each frame's own `timestamp_unix_ms` (ENG-9; row 24). The expiry instant's time of day comes from the session close in force (build).
  - **The slippage percentage applies to entries and exits** by default, and a run's adjustment can narrow it to entries only or exits only (SIM-3; row 26).
  - **The market data API builds today's OHLC from the live seconds, in memory only,** never saved anywhere (FEED-4; row 27).
  - **The repository stays private for now** (REL-4; row 1).
- **Corrected:** the simulator, the strategy spec and the analytics plan counted DTE in trading days. All three now count calendar days, and a DTE falling on a weekend matches no session (`W_DTE_NO_SESSION`). In the build order, today's OHLC moved into B10, and the deploy became C3.

## P0f. Readiness review, the edge and a placeholder, 2026-10-29

**Asked by the operator:** whether the docs are ready for the coding agent to start, with the prompts to start it; meanwhile, the Cloudflare side and nginx for the VPS, and a simple page to serve until the build.

- **Reviewed:** two independent agents read every plan against the decisions and against tickvault's code (`layout.py`, `writer.py`, `reader.py`, `scan.py`, `assembler.py`, its two damage plans). Together they found 7 blockers, 33 items that should be fixed and 21 minor ones in the platform plans, and 5 blockers, 25 should-fixes and 30 minor items in the engine and market data plans. Among the blockers:
  - two owners for the data mode;
  - no way for the feed to read the registry, and no dev sign-in;
  - no design for the hold-out or for sweep trials;
  - no definition of `registry_check`;
  - schema-1 index days with known wrong axes;
  - fixtures tickvault's writer cannot make;
  - the replay store dropping the millisecond timestamp ENG-9 needs;
  - charges stored in a unit their rounding cannot use;
  - no indicator formulas.
  The worked examples (₹62.0251, ₹966.2155, ₹58.7751, ₹478.7155, example A's stops and fills, example B's 12 trials) were recomputed and hold.
- **Fixed** (three agents, one per group, on names fixed beforehand):
  - **Fixed names:** the run owns `data_mode` and `bar_timeframe`; sweeps name declared parameters only, grid or random, each trial a `runs` row; `holdouts`, `409 holdout_locked`; `registry_check` registers each day and writes the market table, independent of the store budget; the registry's file format and its order of first appearance; `SSP_DEV_ACCESS_EMAIL`; charges exact in nano-paise, with GST on the unrounded base and the day total rounded up; brokerage plans chosen per run; `origin` as the one name for choosing among an id's sources; `realised_var_1s`; per-source `ts_ms`; a price of 0 is unknown; one rule for duplicate and out-of-order frames.
  - **Also settled:** the toolchain and crates; the headless runners `ssp-app check decode` and `check run`; Postgres's roles and volume.
  - **Plans corrected:** the indicator table and the expression grammar; the build order (A5 widened to example A, B3 before B2, B8 after B7 and B9).
  - **Decisions:** DEP-6 replaced after PRJ-6.
- **Opened:** row 28, the schema-1 index days (2026-07-23 to 2026-08-31): `axis_untrusted`, left out of runs and refused by the market data API by default; Stage A's gate runs over the trusted days.
- **Written:** [build-prompts.md](next/build-prompts.md): the standing orders the coding agent reads first, one prompt per stage or per milestone, Stage C's, and a resume prompt.
- **The edge** (no sudo by this session; the operator ran the two sudo steps):
  - the tunnel rule added to `~/.cloudflared/config.yml`, validated on a copy first (backup `config.yml.bak-20261029-154637`);
  - the proxied CNAME `strategyspace.beonedge.in` → `beus`;
  - the reusable Access policy **strategy-space team** (Allow, `beonedgellp@gmail.com`) and the application **strategy-space** (whole host, Google only, instant authentication, 24 h);
  - the nginx template given the `/api/feed/` route to 47451 and its unused websocket block removed;
  - the operator installed the site and restarted `cloudflared` at 15:57 IST, after the close, and all four connections came back.
- **Verified** (from this machine, without cookies): `/`, `/health`, `/app.js` and `/api/feed/v1/days` answer 302 to `summer-wave-bff1.cloudflareaccess.com`; Cloudflare itself answers `/robots.txt`; from the box, nginx serves `/` with 200 from the placeholder. The operator's browser opened the page with no sign-in prompt because it already held an Access session (the broker login uses the same team and Google account).
- **The placeholder:** blackbox_trage's apex clock page (`web/`), renamed StrategySpace, in [`release_manager/stacks/strategy_space/placeholder/`](../../release_manager/stacks/strategy_space/placeholder/). It is served by `ssp-placeholder` (`nginxinc/nginx-unprivileged:1.29-alpine`, read-only, `--cap-drop ALL`, 32 MiB, 0.1 CPU, on 127.0.0.1:47450) from `/srv/dev_stack/STRATEGY_SPACE/placeholder`. The first deploy (C3) removes it.
- **The data directory:** the operator made `/srv/dev_stack/STRATEGY_SPACE/data`. It came out root-owned 755, which uid 10001 cannot write, so the operator changed it to 10001:10001 750 (`stat` checked over SSH).
- **Not done:** no code (PRJ-5). The feed's Access application waits for its first consumer. The `.env` remains the operator's. `status.sh --diagnose` reports port 47450 as free although `ssp-placeholder` listens there; the probe needs a look when `release_manager/` is extended (C3).

## A0. The workspace and CI, 2026-10-29

**Asked by the operator:** Stage A of the build order, A0 to A7 in order. A0 is built in commits `073f80a` to `46b5c0e`.

- **Built:**
  - **The Rust workspace** (edition 2024, toolchain 1.98 with rustfmt, clippy and llvm-tools): `ssp-core`, empty until A1, and `ssp-app` and `ssp-feed`, each a library plus a binary that only starts it. With no configuration, `ssp-app` binds 0.0.0.0:47450 and `ssp-feed` 0.0.0.0:47451. Each logs its `configuration incomplete` line naming the missing variables, then its serving line, and stays up. A variable that is set but malformed stops the service. `/health` answers `status` and `version`; `ssp-app`'s also answers `db` (`ok`, `unreachable` within 2 s, or `unconfigured`). `ssp-app` serves the dashboard from `$SSP_HOME/ui/dist` and falls back to `index.html` for client routes.
  - **The schema:** `migrations/0001_init.sql` holds the 23 tables of data-model §2, applied at `ssp-app`'s start by `sqlx::migrate!` under its advisory lock. `0002_seed_costs.sql` seeds 9 sessions, 22 index lot sizes and 75 charge rates, every row unverified.
  - **The worker:** `python/ssp_worker`, the supervisor's skeleton. Unconfigured, it logs both acceptance lines, and it exits 0 on SIGTERM. `uv.lock` pins 35 packages.
  - **The dashboard:** `ui/` with React 19.3, Vite 8.3, TypeScript 7.0, TanStack Router and TanStack Query: a shell with the StrategySpace heading and a home page that reads `/health`.
  - **The images:** `docker/{app,feed,worker}.Dockerfile`, each running as 10001:10001.
  - **CI:** six jobs (rust, python, dashboard, e2e, release, images), each switched on by its files.
  - **The env examples:** both carry every architecture §8 variable plus `SSP_HOME`, 34 keys each.
  - **The test layout** of rule 12: `tests/unit/{app,feed}/`, `tests/integration/{app,feed,support}/`, `tests/python/` and `ui/tests/`. `tests/unit/core/` comes with A1's first module.
- **Verified** on `falcon` (22 cores, 15 GiB, about 4 GiB free; Rust 1.98.1, Node 24.21.0 with npm 12.0.1, uv 0.10.11 with CPython 3.13.15, Docker 28.5.2). `SSP_TEST_DATABASE_URL` named the throwaway `ssp-test-postgres` (postgres:17-alpine, 17.11, on 127.0.0.1:54329):
  - **The RULES.md sweep** passes, every line. `cargo test --locked` runs 40 tests: `ssp-app` 14 unit and 17 integration, `ssp-feed` 6 unit and 3 integration. pytest runs 7, Vitest 7 in 3 files, and `bash -n` checks 17 scripts. `status.sh --do validate` passes, and the env-example diff is empty.
  - **Coverage:**
    - `cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/'`: 96.24% of 213 lines.
    - `pytest --cov=ssp_worker`: 85.29% of 34 statements.
    - `npm run coverage`: 100% of lines and 94.73% of branches.
  - **End to end:** `npm run e2e` started `ssp-app` on 127.0.0.1:47450 against the test database: 1 passed in 830 ms (1.30 s wall).
  - **The images** ran with `--read-only --tmpfs /tmp --cap-drop ALL --security-opt no-new-privileges:true` and no configuration. Each logged its two lines, was `running` after 6 s, and ran as uid and gid 10001.

    | Image | Build wall time | Size |
    | --- | --- | --- |
    | `ssp-app` | 157 s (cold cache, base images pulled) | 93.8 MB |
    | `ssp-feed` | 11 s (sharing that cache) | 85.3 MB |
    | `ssp-worker` | 35 s | 1.02 GB |
  - **The schema's guards:** a test compares each table's columns and types, in order, with a list typed from data-model §2. Six guards were removed in turn, and each one's test failed: the lower-case username, the brokerage price, one unspent hold-out, the data mode, and both triggers. Without `crates/ssp-app/build.rs`, a newly added migration was not embedded.
  - **The worked example:** the NSE option rows in force on 2026-10-29 give example A's charges as 6,202,507,780,000 nano-paise: ₹62.0250778, or ₹62.03 rounded up. On 2026-03-15 the same trades cost ₹58.7750778.
  - **Security and lint:**
    - `cargo audit`: 0 advisories over 227 crates. `npm audit --omit=dev`: 0 vulnerabilities.
    - actionlint 1.7.12: clean.
    - shellcheck 0.11.0 on the 17 release scripts: 0 findings at error severity, 20 at warning (SC2154 12, SC2034 6, SC2054 1, SC2043 1).
- **Decided** (build choices, standing until the operator overrules them):
  - **aws-lc-rs is the one crypto library:** jsonwebtoken uses `aws_lc_rs` and sqlx `tls-rustls-aws-lc-rs`. A scratch lock with jsonwebtoken's `rust_crypto` failed `cargo audit` with RUSTSEC-2023-0071 (`rsa` 0.9.10, no fix) and RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5).
  - **Dependencies:** `[workspace.dependencies]` declares the toolchain table's crates once. Each member depends only on what it reads, so Cargo.lock pins each crate when its first reader lands.
  - **The stage brief's readings:**
    - The unconfigured binds are the container ports: adopted.
    - `SSP_UI_DIR` is replaced by `SSP_HOME`, which compose already sets.
    - `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL` replace `SSP_ADMIN_EMAILS`; A6 reads them.
  - **What "incomplete" means in A0:**
    - the app needs `SSP_DATABASE_URL`, `SSP_ARCHIVE_DIR` and `SSP_APP_DATA_DIR`;
    - the feed needs `SSP_ARCHIVE_DIR` and `SSP_FEED_DATABASE_URL`;
    - the worker needs `SSP_DATABASE_URL` and `SSP_APP_DATA_DIR`.

    The Access and admin variables join in A6, the feed's Access in B10.
  - **Integration tests:**
    - Each makes and drops a database of its own under `SSP_TEST_DATABASE_URL`, and they fail when it is unset, so `cargo test` needs the local Postgres (README).
    - They avoid `#[sqlx::test]`, whose dotenvy would load a `.env` (rule 3).
    - They also spawn each built binary, which tests the acceptance lines and SIGTERM without docker.
  - **The schema's nullability:** a column marked `null`, a later step's timestamp or result, optional request details and free text are nullable; every other column is `not null` (data-model §2).
  - **Typechecking the dashboard:** a `tsconfig.test.json` covers `src` and `tests` with DOM and node types.
  - **The image acceptance** runs as compose will run the images, and checks both uid and gid.
  - **CI's shellcheck** runs at error severity until C3.
- **Corrected:**
  - **Architecture:** §2 (the toolchain heading and the crates' features, each service a library plus a binary, the integration tests' database), §7 (the export, shellcheck) and §8 (`SSP_HOME`, the unconfigured binds, incomplete versus malformed).
  - **Data-model §2:**
    - `window` is reserved in Postgres, so the column is `runs.window_index`.
    - The app generates the ids, and the DDL gives them no default.
    - It lists the added foreign keys and checks, the nullability rule and `run_adjustments`' trigger, and states how the seed table expands into rows.
  - **The other plans:**
    - Http-api §2: `/health` has three `db` states.
    - Analytics-worker §4: the unconfigured worker logs both lines.
    - Dashboard §3: names `pages/shell/`.
    - Build-order A0: shellcheck runs at error severity until C3.
  - **The stage brief's ₹62.02506981** used the reference's rounded transaction charge (₹4.1570). The exact charge is ₹4.1569983, so the total is ₹62.0250778.
  - **The A0 plan's 28 shellcheck warnings** re-measure as 20.
- **Not done:**
  - CI on GitHub runs when the operator pushes.
  - Export stays broken until C3 extends `release_manager/` (architecture §7): `lib/version.sh` reads a root `[package]` version, and `ops_export.sh` wants a root `Dockerfile`. Checked without exporting (rule 2): `cargo_version Cargo.toml` now prints nothing, and `assert_semver` stops on it.
  - `ssp-core` is empty until A1. lightweight-charts, Plotly, React Hook Form, zod and TanStack Table come with their first page (A7).
  - The brief's other readings (`E_UNSUPPORTED`, the queued `analysis` job, the PRJ-6 test clock) belong to A5, A6 and A2.
  - No question row was added.

## A0a. The review's corrections, 2026-10-29

**Asked by A0's review** (pass 1, `CHANGES_REQUESTED`): one low-severity finding, that the feed's plan was not corrected for what A0 built (rules 20 and 21). Fixed in commits `63e5b3f` to `3e6879e`, documents only; no code changed.

- **Corrected:**
  - **The feed's plan** (`63e5b3f`): its status line names the `ssp-feed` skeleton, `GET /health` and its image (A0). Its `/health` row now starts with `status` (`ok` or `unconfigured`) and `version`, as the code answers, and says the fields after them arrive with B10.
  - **The same class elsewhere** (`ce93db6`, rule 17): a grep for "nothing built" across `docs/` found three more pages left stale by A0. The market data library's front page and build log now name the feed's skeleton. The engine's front page now names the worker's skeleton and SIM-4's seeded tables. `docs/README.md` lists the build log's P0f and A0, and this section.
  - **The tests' folders** (`3e6879e`): the feed's plan §10, the simulator §11 and the candles plan §6 named `tests/feed/`, `tests/core/feed/`, `tests/core/` and `tests/core/candles/`, outside rule 12's layout. They now name `tests/unit/core/…`, `tests/unit/feed/`, `tests/integration/app/` and `tests/integration/feed/`.
  - **A0's "CI on GitHub runs when the operator pushes":** it has run. The operator pushed `46b5c0e` and `19fbcd2`, and runs 40915710222 and 40917179003 passed all eight jobs (`gh run view`). On `19fbcd2`, CI's Rust job ran the same 40 tests, `cargo audit` scanned 227 crates, and CI's coverage table matches the local one. The pushes of `61fc509` and `978995c` had failed in phase 0's workflow, which had no Postgres: 9 and 13 integration tests panicked with "SSP_TEST_DATABASE_URL is unset" (the job logs).
- **Decided:** the plans that still say nothing is built (accounts, the simulator, the builder, the store, security ids, candles) keep it. They describe behaviour no commit has built yet, and where A0 made their tables, those are data-model's, whose status names them.
- **Verified** on `falcon` (Rust 1.98.1, Node 24.21.0, uv 0.10.11, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes, every line. `cargo test --locked` runs 40 tests (`ssp-app` 14 unit and 17 integration, `ssp-feed` 6 and 3), pytest 7, and Vitest 7 in 3 files. The dashboard builds to 328.83 kB of JS (104.93 kB gzip). `bash -n` checks 17 scripts, `status.sh --do validate` passes, and both env examples hold the same 34 keys.
  - **Coverage:** `cargo llvm-cov --workspace`: 96.24% of 213 lines (regions 90.97%, functions 95.35%), in 32 s. `pytest --cov=ssp_worker`: 85.29% of 34 statements. `npm run coverage`: 100% of 31 lines and 94.73% of 19 branches.
  - **What the corrected pages now say**, re-measured in this pass (the Rust binaries built from `3e6879e`):
    - `ssp-feed` on 127.0.0.1:47461 with no environment logged `feed configuration incomplete missing=SSP_ARCHIVE_DIR, SSP_FEED_DATABASE_URL` and answered `{"status":"unconfigured","version":"0.1.0"}`. With both variables set, it answered `{"status":"ok","version":"0.1.0"}`. SIGTERM gave exit 0 both times.
    - `python -m ssp_worker` with no environment logged both acceptance lines and exited 0 on SIGTERM.
    - `ssp-app`, migrating a scratch database to version 2, seeded 9 sessions, 22 lot sizes and 75 charge rates, every one unverified.
  - The touched documents' 143 relative links resolve.
- **Not done:**
  - As in A0: the export until C3, and `ssp-core` until A1. No question row was added; the next is 29.
  - Noticed, not this finding's class: 11 table rows of `http-api.md` hold an unescaped `|` inside code, which GitHub reads as a cell break, so those cells render cut short. The pattern predates A0. The feed's plan escapes its pipes.

## A2. The platform's part of A2, 2026-10-30

**Asked by the operator** (2026-10-30): A2, the registry and the calendar for index chains, with seven questions settled before the first key. A2 is the market data library's milestone, recorded whole in [its build log](../market_data/build-log.md) A2 (`d668e72` to `321ec32`). This section names what changed in the platform's own plans.

- **Corrected** (rule 20, `cdedce5`, before any registry code):
  - **[architecture](next/architecture.md) §2:** the toolchain lists `crc32c` 0.6.8, and `registry.lock` uses std's `File::try_lock`, so no lock crate. The runner `ssp-app check register --archive <dir> --registry <dir>` is described, and `c0e9986` matched it to what was built. The `registry` row names `register_index_chains`.
  - **Architecture §3, the market-hours hold:** work is held while either NSE's or BSE's F&O session in force is open on that exchange's trading day. A holiday releases the hold only when both exchanges list it, the close is exclusive, `expiring_index_close` does not end the session, and a trading day with no `fo` row in force is held all day (rule 5). "Day registration" says A2 builds the function and A6 queues it.
  - **[data-model](next/data-model.md) §2 and §5:** `exchange_holidays` is read per exchange.
  - **[build-order](next/build-order.md) A2 and A6:** the registration is a function `ssp-app` calls, with the golden-file tests and the `beonedge` evidence; A6's `registry_check` job calls it. **[build-prompts](next/build-prompts.md)** §1 item 7 names `check register`, and §3 lists A2 among the milestones with `beonedge` evidence.
  - **Row 30** in [questions.md](questions.md): which exchange's session holds work. Either does, meanwhile.
- **Built for the platform:** `ssp-core::calendar::market` (`321ec32`) answers the hold of architecture §3 from `market_sessions` and `exchange_holidays` rows as plain data. The job runners hold from A6. **PRJ-6** is now partly built.
- **Verified:** the RULES.md sweep passes at `321ec32` and at this section's commit, with 261 Rust tests, and `status.sh --do validate` passes. The touched documents' relative links resolve. The numbers are in the market data library's log.
- **Not done:** the hold itself is A6's. No env variable was added, so the env examples are unchanged. The next question row is 31.

## A2a. The operator's answers, 2026-10-30

**Answered by the operator** (2026-10-30): rows 29 and 30, "Confirm both", and the scope of StrategySpace in three sentences. Recorded in `c402c4d` and this section's commit, documents only; no code changed.

- **Decided by the operator** (each decision cites its row, and both rows left their lists):
  - **The keys' spelling** (the market data library's [SID-3](../market_data/decisions.md), row 29): every key is spelled as [security-id-plan](../market_data/next/security-id-plan.md) §2's literal keys are, as A2 built it: `IDX:NSE:NIFTY`, `IDX:NSE:INDIAVIX`, `OPT:NFO:NIFTY:2026-11-03:2420000:CE` and `OPT:BFO:SENSEX:2026-10-29:8200000:PE`. `ssp-core::registry::key` (`175569c`) spells all six kinds that way.
  - **Which exchange's session holds work** ([PRJ-8](decisions.md), row 30): work is held while either exchange's F&O session in force is open on that exchange's trading day, so a holiday listed for one exchange alone still holds work through the other's session. `ssp-core::calendar::market` (`321ec32`) answers so; the job runners hold from A6.
  - **The scope** ([PRJ-9](decisions.md)), in the operator's words: "its only job is to utilise what tickvault is saving and perform backtest and evaluations on the strategies", "exchange should not matter for strategy space", and "i don't actually mind having a classifier that some indices are from bse and others are nse, and infact the f&o stocks are nse only."
- **Corrected** (rule 20, `c402c4d`): the documents that gave rows 29 and 30 as open now cite SID-3 and PRJ-8: [security-id-plan](../market_data/next/security-id-plan.md)'s status, §2 and §5; [architecture](next/architecture.md) §3 and §9; [data-model](next/data-model.md) §2 and §5; the engine's [simulator](../engine/next/simulator.md) §7 and §11 and [analytics-worker](../engine/next/analytics-worker.md) §5 and §8; [build-prompts](next/build-prompts.md) §1 item 8; [docs/README.md](../README.md), the [market data library's front page](../market_data/README.md) and CLAUDE.md. [Build-order](next/build-order.md) §5 still named row 29 as the next row; it is 31. The older build-log sections keep the rows as they stood.
- **Verified** on `falcon` (22 cores, 15 GiB; Rust 1.98.1, uv 0.10.11, Node 24.21.0, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine, 17.11) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes, every line, at `c402c4d`, whose code is `8422efd`'s. `cargo test --locked` runs 265 tests: `ssp-core` 197, `ssp-app` 26 unit and 33 integration, `ssp-feed` 6 and 3. pytest runs 7, and Vitest 7 in 3 files; the dashboard builds to 328.83 kB of JS (104.93 kB gzip). `bash -n` passes on 17 scripts, `status.sh --do validate` passes, and both env examples hold the same 34 keys.
  - **Links:** the 42 Markdown files git tracks hold 597 relative links, none broken; the 15 that this section's two commits touch hold 332.
- **Not done:** no plan carries PRJ-9 yet. No question row was added; the next is 31.

## A2b. The scope applied to the plans, and a parallel build, 2026-10-30

**Asked by the operator** (2026-10-30, Parts 2 and 3 of the prompt whose Part 1 is A2a): apply the scope (PRJ-9) to the plans, documents only, and plan the rest of the build for up to three sessions at once. A3 is not started: it becomes the first milestone of a track. Documents-only commits, from `fc65e2f` to the last that edits this section, each body saying what it changed; no code changed.

- **Built (plans):**
  - **One exchange classifier and names from the data** (`fc65e2f`): `ssp-core::exchange` and `ssp-core::tables` in [architecture](next/architecture.md) §2, with the rule that the exchange is read only for the key's spelling, the charges, the session hours and the holidays; [strategy-spec](../engine/next/strategy-spec.md) §2 loses its list of six names; runs the catalogue cannot back are refused (`422 not_backtestable`). Its library and engine sides are in [the market data library's log](../market_data/build-log.md) A2b and [the engine's](../engine/build-log.md) A2b.
  - **What can be backtested** (`ca382af`): `GET /api/v1/market/underlyings` ([http-api](next/http-api.md) §8: the object, its order, seven reasons with exact messages) and `GET /api/feed/v1/underlyings`, named first among architecture §2's shared names; the dashboard's picker and validation read it ([dashboard](next/dashboard.md) §5, §7); the manual's new page, [underlyings.md](../manual/underlyings.md).
  - **The parallel build** (`a0c9bc4`): [parallel-build](next/parallel-build.md), three tracks (`data`, `engine`, `product`) with their tasks, owned files and migration numbers, needs, the interfaces fixed first, the shared files' landing turn, the worktree mechanism and one prompt per track; `backtest::run`, the run's one entry point, in architecture §2 and the simulator's §1; build-order §4 links it.
- **Decided** (build choices):
  - **The feed's role reads four admin tables:** `lot_sizes` and `charge_rates` join `risk_free_rates` and `market_sessions`, since the feed's catalogue checks lot sizes and charges; none holds a user's data, so a fault in the feed still reads no user's data and writes nothing. Architecture §1, §5, §7 and §8, data-model §2 and §5, the feed's plan §1 and the manual's step 3 say so. A role belongs to the whole cluster, so each test names its own, taken from `SSP_FEED_DATABASE_URL`'s user.
  - **The catalogue** counts an index chain's days from the archive's files and their headers, so an unregistered or unclassified day is still shown; a run's range is checked on its first day for charges and sessions (a row holds until the next), and on every contract its days trade for lot sizes, whether or not it expires in the range (each options day's chain `expiry_date`, and from B3 each future listed on those days); a charge component is required for an exchange and kind when the table holds rows of it for them, which is how the simulator's lookup reads them (no BSE IPFT row, no clearing row).
  - **`ssp-app`'s memory** (architecture §6): 96 MiB for the process, 384 MiB for each of two builder jobs, 96 MiB for the system job, 160 MiB for each of two live replays, 1,280 MiB in all; the engine's log has the day form that fits it.
  - **Before Stage A's gate** only B1, B3 and B6 of Stage B run, the steps the operator's prompt names; B2 waits for the gate with the rest (`2661f3e` moved it there from `a0c9bc4`'s reading of build-order §4's diagram).
  - **The tracks' worktrees** go under `.temp/worktrees/<name>`, which git and docker already ignore, rather than a new hidden folder (RULES.md "Scratch space"); every shared file is edited in a commit landed alone on a fresh rebase; migration numbers `0003` to `0049` are `product`'s, `0050` to `0059` `data`'s and `0060` to `0069` `engine`'s, none planned outside the first.
- **Question added:** **row 31** ([questions.md](questions.md)): the branch rule the tracks need replaces rule 16's "Commit to `main`" and REL-3's "One branch, `main`". RULES.md carries the replacement, marked proposed and not in force; meanwhile rule 16 stands and no track starts. REL-3's status names the proposal.
- **Corrected** (rule 20): PRJ-9's status names the plans that carry it. **After this section** (`22a18aa`), a read-through against the code renamed the admin rows' module `ssp-core::tables` (`ssp-app` has an `admin` module already), said that the classifier's `Exchange` replaces `calendar::market::Exchange`, and fixed four smaller points of the interfaces. Build-order A3 to A7, B2, B3, B7 and B10; build-prompts §1 item 8, build-order §5 and architecture §9 give 32 as the next row. A2a's "no plan carries PRJ-9 yet" was true that hour and is left as it stood.
- **Verified** on `falcon` (22 cores, 15 GiB; Rust 1.98.1, uv 0.10.11, Node 24.21.0, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine, 17.11) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes, every line, at `a0c9bc4`, at this section's commit (`2b852f5`) and after the last commit, all with `8422efd`'s code: 265 Rust tests (`ssp-core` 197, `ssp-app` 26 and 33, `ssp-feed` 6 and 3), pytest 7, Vitest 7 in 3 files, the dashboard's 328.83 kB of JS (104.93 kB gzip), `bash -n` on 17 scripts, `status.sh --do validate`, and 34 keys in each env example.
  - **Links:** the 44 Markdown files git tracks hold 744 relative links, none broken (a script over `git ls-files '*.md'`, as A2a's count was made).
- **Not done:** all the code: A3 onward, which waits on row 31. Part 4 of the prompt, A2's `beonedge` evidence, is a step of its own, once tickvault is idle. The next question row is 32.

## A6. The service, minimal, 2026-10-31

**Asked by the operator** (2026-10-30): Stage A of the build order, A0 to A7 in order, built in three parallel tracks. A6 is the `product` track's first milestone ([parallel-build](next/parallel-build.md) §2.3, tasks 1 to 9). On 2026-10-31 the orchestrator added one task from the `data` track's A3 review: its one high finding was that `registry_check` never wrote `market/daily/<UNDERLYING>.parquet`. A6's code is the 20 commits `12310c2` to `a965216`, landed on `main` between the other tracks' commits; this section's commit is its docs commit.

- **Built:**
  - **Accounts** (`12310c2`, `6011e07`): `ssp-core::access`, the Cloudflare Access JWT check; the development sign-in, on a loopback address only (`SSP_REQUIRE_ACCESS=false`, `SSP_DEV_ACCESS_EMAIL`); the app's login with Argon2id, sessions with a CSRF token, the username and address locks and the first-password change; the admin seeded from `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL`; users created by the admin with a one-time password; and `ssp-app admin reset-password` and `ssp-app admin set-email <email>`.
  - **The repository layer** (`11ec252`): every read is checked against the caller (the owner, a grantee of a shared run, or the admin, read-only and audited), and every write is the owner's; run shares and `GET /shared`.
  - **Jobs** (`f11a2f7`): the queue in Postgres with `NOTIFY ssp_jobs`, claims, leases and cancel; the runner and the market-hours hold over the `market_sessions` and `exchange_holidays` rows (PRJ-6, PRJ-8), a running job queued again at the open; `GET /market/status`, `GET /jobs` and the job stream; `registry_check` queued at start and after each close, calling A2's registration.
  - **The feed's role** (`74ae945`), made at start with `SELECT` on `risk_free_rates`, `market_sessions`, `lot_sizes` and `charge_rates` and nothing else.
  - **The admin's forms** (`63e95f1`): the risk-free rate and its stale reminder, holidays and brokerage plans, with the dashboard's plain pages `/admin/users`, `/admin/rates`, `/admin/holidays` and `/admin/costs`.
  - **Strategies and versions** (`fe39357`, `d9f2433`): http-api §3's routes, validated by `spec`; `validate` checks the underlying against the catalogue.
  - **What can be backtested** (`45bf79e`, `e67020a`): `GET /api/v1/market/underlyings`, answered from a snapshot in memory that is rebuilt after each `registry_check`.
  - **The market table** (`f3baf4d`, the added task): `registry_check` writes each registered day's row through `ssp-core`'s `write_market_days`, and a risk-free rate entered or corrected queues a check that writes again the rows the rate covers.
  - **Runs** (`9b90505`, `b64c068`): `POST /runs` with its refusals, `422 not_backtestable` among them; the run list, a run, its cancel; the builder runner over `backtest::run`, which keeps the run's folder, records its trial and queues its analysis when it ends.
  - **Results and adjustments** (`e68b992`, `a3c22d0`): `metrics`, `daily`, `trades`, `fills`, `equity` and `events` under `?adjustment`, and `POST` and `GET /runs/{id}/adjustments`, computed in the request.
  - **Fixes and tests** (`a4dca4e`, `b28c8b4`, `4c7df33`, `5eea0d0`, `a965216`): RUSTSEC-2026-0383; a run with a brokerage plan, through its adjustment; a hold test that read its count before the handler ran; a failed test's database now dropped; and the runner's start checking the hold again.
- **Verified** on `falcon` (22 cores, 15 GiB; Rust 1.98.1, Node 24.21.0, uv 0.10.11, Docker 28.5.2), with `ssp-test-postgres` (postgres:17-alpine) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes at `a965216`, every line: fmt, clippy, and 758 Rust tests (`ssp-core` 506, `ssp-app` 91 unit and 152 integration, `ssp-feed` 6 and 3); pytest 7 and ruff; the typecheck, Vitest 19 in 7 files and the dashboard's build (341.28 kB of JS, 107.81 kB gzip); `cargo audit` (357 crates, one allowed warning, `paste`) and `npm audit` with no vulnerability; `bash -n` on 17 scripts, `status.sh --do validate`, and 34 keys in each env example. The first test and coverage runs there, while the `data` track's sweep shared the database, failed 37 and 1 integration tests on its connection limit (`sorry, too many clients already`, `PoolTimedOut`); run again once with the database idle, both passed whole.
  - **Coverage** at `a965216`: lines 97.21% of 15,935 (regions 93.85%, functions 96.31%); `ssp-app/src` 96.57% of 6,463 lines (regions 91.28%, functions 94.81%); `ssp-core::access` 93.16% of 117; `ssp-core/src` 97.67% of 9,389; the worker 85.29% of 34 statements; the dashboard 100% of 119 lines and 89.61% of 77 branches. [Code checks](../code-checks.md) names each file's gaps.
  - **End to end:** the Playwright journey passed (1 test, 998 ms) against `ssp-app` built at `a965216`. Two runs at `a3c22d0` met another server on 127.0.0.1:47450 and failed with "Address already in use (os error 98)" instead of testing that server, as the new configuration means them to.
  - **Every new test** failed on its assertion before its code, or, where it was written beside the code, was proven by breaking the code by hand: 229 breaks, each run under the tests, with the sources' SHA-256 checked afterwards. 224 failed at once; each of the other 5 made a test stronger, which the same break then failed.
  - **The one number:** an adjustment answered in p99 15.60 ms (p50 7.94 ms, max 20.22 ms) over 100 new settings, against architecture §3's target of under a second. It ran on the release build, with a new curl connection per request, over example A's run on the engine's fixture days 2026-10-26 to 2026-10-28 (10 fills, 5 trades). 100 repeated settings answered in p50 3.23 ms, max 6.64 ms.
  - **The catalogue route** (the release build, the fixtures, a new connection per request): 1,000 requests without a range in p50 1.39 ms, p99 2.96 ms and max 4.40 ms, and 1,000 with one in p50 1.38 ms, p99 3.05 ms and max 3.59 ms, against http-api §8's target of under 50 ms.
  - **`registry_check`'s memory** over the fixtures (the release build): `ssp-app`'s `VmHWM` was 28,640 kB both with an empty `INDICES/` and after registering the 5 source-days and writing their 5 market rows. The peak is the start's Argon2 hash of the admin's password (19 MiB); the job stayed under it (`VmRSS` 17,868 kB after it, 12,932 kB without its work), against the system job's 96 MiB (architecture §6).
- **Decided** (build choices, standing until the operator overrules them):
  - **The Access check:** `jsonwebtoken` (with `aws_lc_rs`) verifies only the RS256 signature; `ssp-core::access` checks the audience, issuer, `exp`, `nbf` and `iat` itself with 60 s of leeway, and answers `alg: none` as `malformed`. The team's key set is fetched with `reqwest` 0.13.5 over rustls, and again for an unknown key id at most once a minute, a failed fetch included.
  - **Passwords and sessions:** Argon2id at m=19456, t=2, p=1, with `argon2` and `blake2` built at opt-level 3 in dev so the tests stay fast; a hash below those parameters is upgraded at the next sign-in. A session cookie is 32 random bytes and only its SHA-256 is stored; the CSRF token is stored as it is. A sign-in refused during a lock counts as a failure too.
  - **Isolation:** another user's row answers 404, as a missing one does, and the admin's read of another user's row writes an `admin_opened` audit event.
  - **The admin subcommands:** `admin reset-password` prompts twice with echo off; a password given as an argument is a usage error (exit 2).
  - **The runner** checks the hold and cancellation every tick (1 s) and renews a lease every 20 s of the injected clock. A stopped job's handler task is aborted, and its blocking work gets a stop flag that is set when that task is dropped: the builder's run (`b64c068`), and `registry_check`'s, which checks it before each day's market row. `ssp-core`'s `register_index_chains` takes no stop, so a check stopped at the open first finishes registering, about 1 s a date (A2's 988 ms), and then writes no further row. A job a tick claimed just before the open goes back to the queue unstarted when the runner starts it, with no attempt or requeue counted (`a965216`).
  - **`registry_check` after a close:** the runner lists the archive at most once a minute from the close to midnight, and queues a check whenever that day's file count grows, unless one is already queued; at start it queues one unless one is queued.
  - **`GET /market/status`'s `held_jobs`** counts the caller's queued jobs, and every queued job for the admin.
  - **Job limits:** `SSP_MAX_JOBS_PER_USER`, `SSP_MAX_BUILDER_JOBS` and `SSP_MAX_ANALYSIS_JOBS` seed their `settings` rows at start when absent (1, 2, 2); a claim with no row claims nothing. Claims take one advisory lock, then `SKIP LOCKED`, so each claim counts the limits once.
  - **Playwright fails when 127.0.0.1:47450 is taken** instead of reusing the server there (`reuseExistingServer: false`), since three worktrees share the port.
  - **The feed's role** is made at start from `SSP_FEED_DATABASE_URL`'s user, its password sent as a SCRAM-SHA-256 verifier computed in `ssp-app` (4096 rounds) on a connection with statement logging off, so no statement or log carries it; the password must be printable ASCII (SCRAM's SASLprep is then the identity). Every table grant in `public` is revoked, then `SELECT` granted on the four tables; the owner role or a superuser is refused. Unset, the role is not made and a warning says so.
  - **The admin's forms:** a brokerage plan's source is "entered by <username>" and its note is optional; a rate correction keeps who entered the row and when, and its audit event holds the old and new rate and the note; the stale reminder is also due when no rate is entered (`last_entered_ts` null). Money on the forms is in paise.
  - **The catalogue in memory:** `ssp-app` keeps a snapshot of the catalogue's inputs (the archive's listing and headers, the registry, and the `lot_sizes`, `charge_rates` and `market_sessions` rows), read at start and again after each `registry_check`, and builds each answer from it for the range asked, so a request opens no file. With no `SSP_ARCHIVE_DIR`, or before the first build succeeds, the route answers `422 unconfigured`. An admin change of lot sizes, charge rates or sessions rebuilds it once B9 adds those routes; A6 has none.
  - **The charge rates' loader drops "brokerage" from a GST row's `applies_to`** (seed rows 41 on), since brokerage is no `charge_rates` component and `costs::gst()` adds the brokerage to GST's base itself; any other unknown name refuses the load, and the catalogue then answers `422` until it loads.
  - **`ssp-app`'s modules** `catalogue` (the snapshot) and `clock` (the injected clock the hold, the sessions and the reminder read) join architecture §2's list.
  - **The market table:** `registry_check` writes it one day at a time, for each source-day it registers and for each registered day whose file has no row yet (the rows a check stopped at the open, or one whose process died, did not write), with the `market_sessions` and `risk_free_rates` rows read when it starts (a job that cannot read them fails before it registers, and is tried again). A day whose columns cannot be opened gets no row, never a partial or filled one, and a row written before is left as it was; the job records the day and the error under its progress's `market.refused` and goes on, and the next check tries that day again. One call over all the days was rejected, since it stops at the first day it cannot open.
  - **A risk-free rate entered or corrected** queues, in its own transaction, a `registry_check` whose target names the days that rate covers, `{"market_days": {"from": its effective_from, "to": the day before the next row's, or null}}`; the job writes the market rows of those registered days again with the rates then in force, and is held during the session like every job.
  - **`POST /runs` checks in this order:** the fields (`400 validation_failed`, each named); the caller's own strategy version (404 otherwise, the admin's included); `spec`'s run checks (`422 validation_failed` with `E_BAR_TIMEFRAME` or `E_SERIES_FOR_MODE`); `ohlc` and `hybrid` (`422 unconfigured`, BAR-4) and the fill models the engine builds in B4 (`same_touch`, `ltp`, `next_bar_open`: `422 unconfigured` naming B4), rather than queueing a run the engine refuses; a locked, unspent hold-out the range touches (`409 holdout_locked` with its dates); then the catalogue over the range, through the engine's `spec::underlying` (`422 unconfigured` when it is not built, `422 validation_failed` with `E_UNDERLYING` for a name it lacks, `422 not_backtestable` with the reasons of the instruments the legs trade, or the underlying's own when it lists none, as for India VIX). Only then are the run row and its `builder_run` job written, in one transaction.
  - **`position_in_queue`** counts the queued `builder_run`, `sweep` and `walk_forward` jobs ahead of the run's in claim order (priority, then age), across users.
  - **`POST /runs/{id}/cancel`,** the owner only: a queued run and its job are cancelled together at once (`202 {"run_id","cancelled":true}`); a claimed or running job is asked to stop through `cancel_requested` (`"cancelled":false`), which the runner acts on within a tick; a finished run is `409 conflict`.
  - **`GET /runs/{id}`** serves the run's configuration, its base view (the version's own filters and slippage), its job as `GET /jobs` shows it, its analyses, `shared_by` for a grantee, and `rate_table_as_of_ts`. The days it left out and why are in its job's `progress.left_out` once it is done, and no links to its results are served, since each results route is the run's own path.
  - **The results routes** read the finished run's folder, `users/<owner>/runs/<id>/`, through the engine's `results` readers; a run not done answers `409 conflict`. `?adjustment` is `base` or one of the run's own adjustments (any other id 404); absent, the run's current adjustment, or the base view. Money is served as integer paise named `*_paise`, nano-paise columns as decimal strings named `*_nano_paise`, and sides, reasons, weekdays, statuses and sources by their stored names.
  - **`GET /trades`** filters by `dte`, `weekday`, `month`, `date_from`, `date_to`, `side`, `leg`, `exit_reason` and `result` (a win is a net above 0 and a loss below, as the metrics count them), sorts by `entry_ts`, `net_pnl`, `mae` or `mfe` with ties by trade id, pages with an offset cursor (a run's files never change, so a time-and-id cursor was rejected), and computes its metrics on the filtered set; `GET /daily` applies the day filters to the view's days.
  - **`GET /equity`** serves the stored curve for the base view and one day's stored points for `?date` in any view. Under an adjustment it serves the curve at day resolution, the running sum of the kept days' net P&L, marked `"resolution": "day"`, since a view keeps no intraday curve; the sum is unknown from the first kept day whose net is unknown. `format=arrow` answers 400 until a chart needs it. `GET /fills` serves the fills as executed, and `GET /events` the decision log by `?date` and `?kind`.
  - **The builder runner** reads the run, its strategy version, the catalogue snapshot over the run's range and that snapshot's registry, the sessions, lot sizes and charge rates, and the run's brokerage plan; removes a `.partial` folder a crashed attempt left; and calls `backtest::run` on a blocking thread. Each progress report is written to the job's progress and the run's `days_done`. On success the folder is renamed and the job ends done with the summary; on an error the `.partial` folder is removed and the job fails with the engine's message.
  - **A run waits for registration:** no `builder_run`, `sweep` or `walk_forward` job is claimed while a `registry_check` is queued, claimed or running; and a run whose range holds an archived day of its underlying that the registry lacks, with no `registry_check` finished since the job was made (done, failed or cancelled), queues one (target `{"for_run": <run>}`) and goes back to the queue with `awaiting_registration`. A day that registration refuses whole, or that a failed check left unregistered, stays unregistered, and the run then goes ahead without it.
  - **A run's status mirrors its job's** in the same transaction: running when the job is marked running, queued when it is queued again (at the open, awaiting registration, or after its lease lapsed), and done, failed or cancelled with the job, failed with the job's error too when the runner fails a job whose lease lapsed on its last attempt. Done also writes the run's metrics (the base view's whole `metrics.json`), its days, `results_bytes` and `cost_rows_unverified` (true when the metrics carry "charges from unverified rates"), records its trial (source `run`, the base view's `daily.parquet`) and its family's count, and queues its full analysis: an `analyses` row and an `analysis` job, whose seed is the first 8 bytes of SHA-256 of `"<run>/base/full"`, read big-endian.
  - **`POST /strategies/validate`** checks the document's underlying against the catalogue over every day (`spec::underlying::check_underlying`): a name the archive lacks is `E_UNDERLYING` (`400 validation_failed`), and one it cannot back the warning `W_NOT_BACKTESTABLE` with its reasons; without an archive the check is skipped. Saving a strategy or a version does not check it, so a document can be saved before its underlying's days are archived; a run is refused then.
  - **Strategies' times** are served as `created_ts` and `updated_ts` (Unix ms, http-api §1); `?archived=true` lists archived strategies beside the others; a user naming another `owner_id` is answered 404; a refused document's details are `{"path","problem","message"}`, its code as the problem.
  - **`POST /runs/{id}/adjustments`,** the owner only, on a run that is done (409 otherwise): the settings are `ssp-core`'s `Settings` (unknown keys refused); `slippage_pct` may be a decimal string in place of `slippage_pct_ppb` (not both; 0 or more); lists are sorted and deduplicated, so the canonical settings hash to one SHA-256 per run. A setting the run has answers 200 with its row and `trial_recorded` false, and becomes current again. A new one is computed in the request by `ssp-core`'s `adjust` over the run's stored fills, trades and days, with the charge and brokerage rows the run used as they were when it ran (the builder keeps their values in its job's done summary, `charge_rows` and `brokerage_rows`, beside `run.json`'s ids), its capital and strategy, and the base view's unverified-rates label; its view is written under `analysis/<adjustment>/` through a `.partial` folder; then, in one transaction, its trial (source `adjustment`), its row, its full analysis (seed `"<run>/<adjustment>/full"`) and the run's current adjustment, answering 201. A race that stores the same setting first removes the view written and answers the stored row.
  - **An adjustment's answer** carries the base metrics' keys (the engine's whole metrics, not a headline subset) plus `family_trials`, the family's trial count after it; `run_adjustments.metrics` stores the metrics without that count, and `GET /runs/{id}/metrics?adjustment` and `GET /runs/{id}/adjustments` serve them so.
  - **RUSTSEC-2026-0383** (`webpki-root-certs` 1.0.9, below `reqwest`'s `rustls-platform-verifier`): the lockfile takes 1.0.11 (`cargo update -p webpki-root-certs`), keeping `reqwest` and its features.
  - **The tests:** `zstd` is a dev-dependency of `ssp-app`, so its integration tests write archive days of their own (`tests/integration/support/archive.rs`); `ssp-core`'s `cfg(test)` helpers cannot reach them. A test's pool close is bounded at 10 s and fails naming the cause, and a spawned `ssp-app` is killed when its handle drops (`f11a2f7`), after a run hung in `TestDatabase::drop`, whose `pool.close()` waited for a connection a test's `PgListener` still held. A test that fails before its own drop still drops its database (`5eea0d0`): `TestDatabase`'s `Drop` does it on a thread of its own and never panics.
- **Corrected:**
  - **Adjustments read the run's own charge and brokerage rows.** They read the rows' current values by `run.json`'s ids, so `PATCH /admin/brokerage-plans/{id}` after a run changed every later adjustment's brokerage, GST and net P&L, or made them unknown when the row was renamed or moved (the A6 review). They now read the values the run was charged with, as simulator §10 and data-model §3 have it.
  - `a4dca4e`'s body says `paste` 1.0.15, the allowed warning, is not pulled in by `ssp-app`. It is, through `ssp-core`'s Greeks: `blackscholes` 0.24.0, `statrs`, `nalgebra`, `simba`, `paste`. The warning does not fail `cargo audit`.
  - **[http-api](next/http-api.md) §3** wrote `created_at` and `updated_at`, and §4 `rate_table_as_of` and the adjustments' `created_at`: served as `*_ts` by §1's convention. §4's `GET /runs/{id}` now names `progress.left_out` and no links, its cancel row the two answers, and its equity row the day resolution under an adjustment.
  - **[architecture](next/architecture.md) §2** names `catalogue` and `clock` among `ssp-app`'s modules, and **§6**'s row for the one system job says that `registry_check` also opens each new day's bid and ask columns for its market row (`write_market_days`), not only its axes.
- **Not done:**
  - `DELETE /runs/{id}`, `GET /runs/{id}/breakdown`, `POST /runs/compare` and `format=arrow`.
  - The catalogue rebuilt on an admin change of lot sizes, charge rates or sessions, whose routes are B9's; strategy copies and the sharing pages (B9, ACC-5).
  - The worker that runs the queued `analysis` jobs (B6); sweeps, walk-forwards, and the hold-out's lock and spend routes (B7); the risk-free rate in a run's Greeks (B5); `SSP_MAX_EVENTS_PER_RUN`, which nothing reads yet.
  - `registry_check`'s memory on a real archive day: the market row opens a day's bid and ask columns (A3 measured 10 to 14 columns at 90 to 131 MiB), and no A6 step runs it over `beonedge`'s archive. A6 asks for no evidence on `beonedge`.
  - A failed test still leaves the feed role it named (`ssp_feed_<uuid>`; only its database is dropped), and a test killed outright, by a timeout, leaves its database too. The orchestrator's half-hourly sweep of `ssp-test-postgres` drops such databases, not the roles.
  - CI has not run on `main` since `63a9f2d`; the operator pushes.
  - No question row was added; the next is 33.
- **Hand-off:**
  - **The operator's message of 2026-10-31 00:1x IST**, "write a command with timeouts this command has ran for too long and hasn't completed": the hang was `TestDatabase::drop` awaiting `pool.close()` while a test's `PgListener` held a connection, fixed in `f11a2f7` (above); every build, test and coverage command of the track has run under `timeout --kill-after=30` since.
  - **The operator's editor buffer of `tests/integration/app/builder.rs`:** no copy of it was found: the only `builder*.rs` files are the four checkouts' own `jobs/builder.rs` and `tests/integration/app/builder.rs`, the latter identical to git's in all four. Nothing was taken from the buffer, and the committed file, last changed in `b28c8b4`, stands.

## A7. The dashboard, minimal (its build), 2026-10-31

**Asked by the operator** (2026-10-31 10:2x IST): build A7 while the workflow reviews B6, in a second worktree of the `product` track (`.temp/worktrees/product-a7`, `track/product-a7`), each task landed on `main` by rebase and fast-forward. A7's review, its close and Stage A's gate evidence on `beonedge` stay the workflow's later steps. A7's build is the 7 commits `21e4b73` to `5eec747`, its design first (rule 20); this section's commit is its docs commit.

- **Built:**
  - **`check run`'s design** (`21e4b73`): [architecture](next/architecture.md) §2 fixes its flags and the admin rows file it reads, `check register`'s file, of which it reads `market_sessions`, `lot_sizes` and `charge_rates`.
  - **`ssp-app check run`** (`0f305ba`): a builder document run through `backtest::run` over the archive with no database, the registry folder `check register` left and the admin rows file, writing the run under `<out>/run/` and reporting the days run, traded and left out, the base view's metrics, one adjustment's, the rows used, the largest open day's bytes, each phase's time and `VmHWM`.
  - **Sign-in and the shell** (`efa76ea`): the login page, the first-password change, every other page behind the session, sign-out, and the market-hours banner.
  - **The builder** (`66a08a8`): A5's features on one form, the entry switch, the catalogue's underlying picker, validation by path, the JSON preview and the save.
  - **Run setup and the jobs list** (`5251776`): the range checked against the catalogue before Start, the base view read-only, the unbuilt choices disabled with why; jobs with progress, held and requeued notes, and cancel.
  - **The results page and its adjustments panel** (`ead386e`): the view named; the headline tiles with their sample sizes; equity, underwater and daily P&L; the trade list filtered by DTE 0 to 6 and weekday; the panel's slippage percentage, VIX rule, DTE and weekdays, and the list of adjustments.
  - **The Playwright journey** (`5eec747`): sign in, build the straddle, run it, read its trades, apply a VIX rule and a slippage percentage, and see the tiles change with no new run.
- **Verified** on `falcon` (22 cores; Rust 1.98.1, Node 24.21.0, uv 0.10.11), with `ssp-test-postgres` (postgres:17-alpine) on 127.0.0.1:54329:
  - **The RULES.md sweep** passes at `5eec747`, every step on its first run (11:24 to 11:27 IST, `.temp/product-a7/sweep.sh`): fmt, clippy, and 807 Rust tests (`ssp-core` 530, `ssp-app` 99 unit and 169 integration, `ssp-feed` 6 and 3); ruff and pytest 94; the typecheck, Vitest 70 in 21 files and the build (382.96 kB of JS, 119.17 kB gzip); `cargo audit` (357 crates, the one allowed warning, `paste`) and `npm audit` with no vulnerability; `bash -n` on 17 scripts, `status.sh --do validate`, and 33 keys in each env example. Two task commits' `cargo test` runs (tasks 2 and 7) met the shared database's connection limit (`too many clients already`, or an app that did not start serving); each passed whole when run again once.
  - **Coverage** at `5eec747`: Rust lines 96.95% of 17,345 (regions 93.57%, functions 95.49%), `check_run.rs` 91.53% and `check_run_report.rs` 30.30%; the worker 90.86% of 722 statements; the dashboard 98.93% of 658 lines and 88.86% of 566 branches. [Code checks](../code-checks.md) names each file's gaps.
  - **End to end:** the smoke test and the journey passed (2 tests, 4.2 s) against `ssp-app` built at `5eec747`, each run over a database and a data folder of its own, both gone afterwards.
  - **`check run` against the job:** its integration test runs example A over the examples fixture's seven days through the `builder_run` job, then through the binary with the admin tables dumped from that database by the manual's `json_build_object` query; the base view's metrics, the days, `left_out` and the rows used are equal, and so are an adjustment's metrics (slippage 1.5%, VIX above 15.00 at the entry, Monday, Wednesday and Thursday) and `POST /runs/{id}/adjustments`'s, but for `family_trials`.
  - **Every new test** failed on its assertion before its code or under a break of its code by hand: the three `check run` binary tests against a stub runner; the CLI's four by six breaks; the dashboard's by 56 breaks over four tasks (13, 12, 11 and 20), each run under Vitest with the sources' SHA-256 checked afterwards. One break, the login's own redirect to the password change, failed nothing, since the session guard redirects too; the login now always goes home, and the guard's break fails both tests. The journey failed on its assertion (the adjustment not shown) with the results page's view switch broken, and passed once restored.
  - **The form's document on the server:** the builder's straddle, written by `draft.ts`, validated `200` on `ssp-app` over the examples fixture, and a momentum leg with an entry at a time answered `E_ENTRY_WINDOW` at `/legs/0/momentum`.
- **Decided** (build choices, standing until the operator overrules them):
  - **`check run`'s flags** differ from the sentence planning wrote (`--strategy --underlying --from --to --report`): the document names its own underlying, so `--underlying` goes; `--registry` reads `check register`'s folder and never writes it; `--out` holds the run's files; `--adjustment` names one adjustment's settings as `run_adjustments.settings` stores them (`slippage_pct_ppb`, not the route's decimal string); and the report goes to stdout like the other runners'. It runs per second with `next_touch`, no capital, no brokerage plan and no untrusted day, the strategy named `file:<file name>`, version 1.
  - **The largest open day** is found by opening each run day's columns again after the run, one at a time, timed apart as `measure_ms`, since `backtest::run` reports no bytes; `VmHWM` is read once, at the end, so it covers the run, the adjustment and that pass.
  - **No form or chart library yet:** the builder keeps its draft in React state and the server's `validate` stays the authority; equity, underwater and daily P&L are SVG. React Hook Form with zod, TanStack Table, lightweight-charts and Plotly ([dashboard](next/dashboard.md) §1) wait for the pages that need them (B8's replay and figures).
  - **Rupees typed become paise exactly** from the decimal text, and text with more than two decimals goes to the server as typed, to be refused there; India VIX becomes `value_x100` the same way.
  - **The session:** every page but `/login` and `/change-password` sits under one guard, which sends no session to the login and a password still to change to its page; the query client retries no 4xx answer. The change page is built in A7, since an account the admin creates must change its one-time password before any page opens.
  - **Refreshing:** the banner reads `market/status` every minute; the jobs list polls `GET /jobs` every 2 s while a job is queued, claimed or running, and the results page polls its run while it is queued or running. The job stream waits for the top bar's job indicator (B8).
  - **The underlying picker** enables an index whose options the catalogue backs, and disables every other underlying with the catalogue's reasons; a stock, which has no options, says the builder trades index options until B5 builds futures and equity legs.
  - **Run setup's range** starts as the underlying's options days in the catalogue; the brokerage plans are read from the admin's route, so a user is offered none, "excl. brokerage", until a user's route exists.
  - **The tiles' sample sizes** name their unit (days, trades, fills, wins, losses); the percentage slippage says "unset" when the metrics carry "slippage % not set", net P&L "excl. brokerage" when they carry that label, and a run charged from unverified rates names those rows from its job's `charge_rows`.
  - **The end-to-end server** (`ui/tests/e2e/serve.sh`) makes a database `ssp_test_<32 hex>` on `SSP_TEST_DATABASE_URL`'s server and a data folder under `target/e2e-data/`, and drops both when Playwright stops it with SIGTERM, so every run starts clean; one killed outright leaves a database the half-hourly sweep drops. CI's e2e job names `SSP_TEST_DATABASE_URL`. During a weekday session the journey enters that day as a holiday of NSE and BSE in its own database, so its run is not held.
- **Corrected:**
  - **Rupees to paise through a float:** the builder's first conversion gave 100 paise for 1.005 rupees, and its test expected 101; both were wrong, since a third decimal is no paisa (`66a08a8`).
  - **[architecture](next/architecture.md) §2**'s `check run` sentence, written in planning, is replaced (`21e4b73`).
  - **A6's smoke test** read the health on `/`, which now needs a session; it signs in first.
- **Not done:**
  - **Stage A's gate evidence:** `check run` on `beonedge` in `ssp-check-a7` (build-order A7's Evidence), the workflow's step after A7's review.
  - The dashboard's parts build-order A7 does not list: the builder's Parameters section and option chain panel (SPEC-1), its types generated from the JSON Schema, the run setup's calendar, the jobs list's start and duration (the job view carries no times), "keep as adjustment" from the trade filters, the panel's excluded dates and regimes, the admin's read-only panel on another user's run, sharing, compare, sweeps, replays, analyses and their figures.
  - `check_run_report.rs` maps every refusal but `not_backtestable` with no test.
  - CI has not run on `main` since `63a9f2d`; the operator pushes.
  - No question row was added; the next is 33.
- **Hand-off:** at about 10:45 IST, to stop its own probe server, this session ran `pkill -f 'target/debug/ssp-app$'`, which could also have matched another worktree's `ssp-app` started with no arguments; every later stop was by PID. Its status note is `.temp/tracks/product-a7-early.md`.

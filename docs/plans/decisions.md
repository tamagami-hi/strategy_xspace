# Decisions in force

**The locked record of what the operator has decided for the platform, and of the build choices the operator has let stand.** Read it whole at the start of every session, after RULES.md and CLAUDE.md, then the decisions file of the group the task is in.

**How it is kept:**
- **Only the operator makes or changes a decision.** A change is written here the day it is made: the new row takes the old row's place, and the old one moves to "Replaced" with the date and the reason. Nothing is dropped silently.
- **A choice the build made** is marked "build". It stands until the operator overrules it.
- **Status:** **in force** names what carries it; **decided, not built** names the plan and the phase; **open** names the question row.
- **Where the code and this file disagree,** the code says what runs and this file says what was decided. Correct whichever is wrong in the same change, and say so (RULES.md rules 20 and 21).
- **Ids carry their topic's prefix** and are never reused. Question rows are one sequence across every group's `questions.md`.

**Where each group's decisions are:**

| group | file | prefixes |
| --- | --- | --- |
| **the platform** | this file | PRJ the platform, SAF safety, STK the stack, ACC accounts and access, DEP deployment and the edge, REL releases and CI, DOC the documents |
| **the market data library** | [docs/market_data/decisions.md](../market_data/decisions.md) | SRC the source, CACHE the replay store, REP replay across days, SID security ids, BAR bars, FEED the market data API |
| **the backtest engine** | [docs/engine/decisions.md](../engine/decisions.md) | ENG the engine, SPEC the strategy builder, SIM the simulator, PY Python analytics, ANA analytics, VAL validation and optimisation |
| **each strategy** | `docs/strategies/<strategy>/decisions.md` | its own, chosen when its folder is made ([strategies/README.md](../strategies/README.md)) |

## 1. The platform

| id | decision | since | status |
| --- | --- | --- | --- |
| PRJ-1 | **A backtesting platform for algorithms trading the Indian stock market, with a strategy analytics dashboard, able to stream market data.** | the operator, 2026-10-28 | decided, not built: [the plan](strategy-space-plan.md) |
| PRJ-2 | **Two kinds of backtest:** second by second on the snapshot data tickvault downloads every second, and on OHLC data of various timeframes (1, 3, 5 minutes and so on). The market data side is SRC, REP and BAR in the [library's decisions](../market_data/decisions.md). | the operator, 2026-10-28 | decided, not built: phases 1 to 4 |
| PRJ-3 | **Structure, exploration and recorded decisions come before any implementation,** starting with a git repository. | the operator, 2026-10-28 | in force: phase 0 |
| PRJ-4 | **A multi-user platform:** the operator and a teammate at the startup now, two of them running work at the same time, and a subscription product for a wider audience later. Each user's strategies, runs and results are their own. | the operator, 2026-10-29 | decided, not built: [accounts-and-access](../completed/accounts/accounts-and-access.md) |
| PRJ-5 | **No code until the plans are complete.** Context, evidence and plans are gathered and committed first, solid enough that a coding agent can build the whole application from them in one pass, as much of it as possible. | the operator, 2026-10-29 | in force: [build-order](next/build-order.md) |
| PRJ-6 | **No backtesting while the market is open.** On a trading day (every weekday that is not an exchange holiday in the calendar), during the F&O session in force (`market_sessions`), no job runs: runs, sweeps, walk-forwards, analyses, replays with a strategy attached, and the replay store's builds. Work submitted then waits in the queue and starts after the close; a job still running at the open is stopped and queued again, keeping a sweep's finished trials and a walk-forward's finished folds. Signing in, building strategies, reading finished results and adjusting them (the engine's ANA-6; their Python analyses wait for the close), replaying a past day without a strategy, and the market data API stay available. | the operator, 2026-10-29 (what counts as backtesting and how the queue holds it: build, the conservative reading) | in force for `ssp-app`'s jobs: `ssp-core::calendar` answers whether either exchange's session is open (A2, `321ec32`, PRJ-8), and `ssp-app`'s job runner claims nothing during it, stops a running job at the open and queues it again (A6, `f11a2f7`, `a965216`); the worker's analyses (B6), the store's builds (B2) and the replays with a strategy (B8) are held as they are built: [architecture](next/architecture.md) §3 |
| PRJ-7 | **The build proves the engine first on the NIFTY short straddle** of the strategy spec's example A (sell the ATM call and put, 25% leg stop-losses, one re-entry at cost, exit 15:15), with its entry and exit times set in the builder's fields (the engine's SPEC-4), run from the dashboard over every archived NIFTY day. Index option chains are stored first, then index futures, then stocks (was row 8). | the operator, 2026-10-29 (who named no other strategy and asked for the times to be fields) | partly built in A5 (`65d05dd`, `c04ba80`, [engine build log](../engine/build-log.md) A5): example A runs through `ssp-core::backtest::run` over two fixture days, every fill worked out by hand; its run from the dashboard over every archived NIFTY day is A6's and A7's: [build-order](next/build-order.md) Stage A |
| PRJ-8 | **The market-hours hold (PRJ-6) follows either exchange** (was row 30): work is held while either exchange's F&O session in force is open on that exchange's trading day, so a holiday listed for one exchange alone still holds work through the other's session, and a weekday with no `fo` row in force for an exchange is held all day ([architecture](next/architecture.md) §3). | the operator, 2026-10-30 ("Confirm both": row 30's reading, as built) | in force: `ssp-core::calendar::market` answers it (A2, `321ec32`), and `ssp-app`'s job runner holds by it over the `market_sessions` and `exchange_holidays` rows (A6, `f11a2f7`): [architecture](next/architecture.md) §3 |
| PRJ-9 | **StrategySpace backtests and evaluates strategies on what tickvault saves, and the exchange does not matter to it.** In the operator's words: "its only job is to utilise what tickvault is saving and perform backtest and evaluations on the strategies", "exchange should not matter for strategy space", and "i don't actually mind having a classifier that some indices are from bse and others are nse, and infact the f&o stocks are nse only." | the operator, 2026-10-30 | decided, not built: carried since 2026-10-30, as the operator's prompt of that day set out, by [architecture](next/architecture.md) §2 (the exchange classifier, read only for keys, charges, sessions and holidays; the underlyings named by the archive; the catalogue of what can be backtested), [security-id-plan](../market_data/next/security-id-plan.md) §2 and §3, [strategy-spec](../engine/next/strategy-spec.md) §2 and §9, [simulator](../engine/next/simulator.md) §2, §6 and §8, [data-model](next/data-model.md) §2 and [http-api](next/http-api.md) §8; partly built in A3 (`eb51cae` to `648196d`, [market data build log](../market_data/build-log.md) A3): the classifier, the `tables` rows, the underlyings named by the archive, registration's `unclassified` list, the SENSEX day and the catalogue for the index chains and India VIX; in A4 (`39c1cf7`, [engine build log](../engine/build-log.md) A4): each fill charged from the rows of its underlying's exchange; in A5 (`65d05dd`, `c04ba80`, [engine build log](../engine/build-log.md) A5): `E_UNDERLYING` and `W_NOT_BACKTESTABLE` against the catalogue, a run refused with the catalogue's reasons before it starts, and one document run over NIFTY, BANKNIFTY and SENSEX, each with its own keys, lot, charges and session; in A6 (`45bf79e`, `b64c068`, `d9f2433`, [build log](build-log.md) A6): `GET /api/v1/market/underlyings` answered from memory, a run refused with `422 not_backtestable` before any job is made, and `validate` checking the underlying against the catalogue; the rest from A7 and B10 ([build-order](next/build-order.md)) |

## 2. Safety

| id | decision | since | status |
| --- | --- | --- | --- |
| SAF-1 | **The platform places no orders and holds no broker credential** (RULES.md rule 1). The operator asked for backtests, analytics and streaming; any order path is a new decision. | build, 2026-10-28 | in force: no order code exists |
| SAF-2 | **The archive is read-only** (RULES.md rule 4, SRC-3). | the operator, 2026-10-28 | in force: mounted `:ro`; the release scripts never touch it |

## 3. The stack

| id | decision | since | status |
| --- | --- | --- | --- |
| STK-1 | **Rust is the primary backend** and drives the backtests. | the operator, 2026-10-28 | decided, not built |
| STK-2 | **The dashboard is served from the same image and port as the service,** as in env_home and blackbox_trage. Its framework is STK-4. | build, 2026-10-28 | in force: `ssp-app` serves `$SSP_HOME/ui/dist`, and `docker/app.Dockerfile` puts the dashboard at `/app/ui/dist` (A0, `5894323`, `978995c`, `14acc09`) |
| STK-3 | **Python for analytics and charts only** (the engine's PY-1): it reads the results the Rust engine stored and never calls the engine or runs a user's code. | the operator, 2026-10-29 | decided, not built: [architecture](next/architecture.md) |
| STK-4 | **The dashboard is React, Vite and TypeScript** (one toolchain across the operator's projects), with TradingView's lightweight-charts for price, candles and replay, and Plotly for analytics (was row 2). | the operator, 2026-10-29 | decided, not built: [dashboard](next/dashboard.md) |
| STK-5 | **Postgres in the stack's own container,** `ssp-postgres`, as the broker login runs `cbl-postgres`: users, sessions, strategies, runs, jobs and the admin tables. Bulky results (trade lists, equity curves, trial series) are Parquet files in the data volume (was row 3). | the operator, 2026-10-29 | decided, not built: [data-model](next/data-model.md) |
| STK-6 | **One origin for the dashboard:** axum serves the pages, the API and the replay stream from one service. | the operator, 2026-10-29 | decided, not built: [architecture](next/architecture.md) |
| STK-7 | **Four containers in one compose project:** `ssp-app` (the dashboard and its API, builder runs, replays), `ssp-worker` (the Python analytics and charts, the engine's PY-2), `ssp-feed` (the market data API, MD's FEED-1), `ssp-postgres`. | build, 2026-10-29 | decided, not built: [architecture](next/architecture.md) §1 |

## 3a. Accounts and access

| id | decision | since | status |
| --- | --- | --- | --- |
| ACC-1 | **Two sign-ins, one after the other:** Cloudflare Access with Google, which admits only the team's emails, then the app's own login with a username and password. Each account is bound to one Google email, and the app refuses a session whose Access email is not that account's. An app session lasts 7 days. | the operator, 2026-10-29 | in force: `ssp-core::access` checks the Access JWT, then the app's own login, each account bound to one email, with sessions of `SSP_SESSION_DAYS` days (7 by default) (A6, `12310c2`): [accounts-and-access](../completed/accounts/accounts-and-access.md) §2 |
| ACC-2 | **The admin creates every account;** there is no sign-up page. | the operator, 2026-10-29 | in force: there is no sign-up route; the admin creates accounts with `POST /api/v1/admin/users` (A6, `12310c2`) |
| ACC-3 | **The admin account is seeded from the `.env`** (username, password, email). The admin manages users, the replay store's budget and storage, lot sizes and charges, and running jobs. | the operator, 2026-10-29 | partly built: the admin is seeded from `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL` at the first start and manages users, with `ssp-app admin reset-password` and `admin set-email` (A6, `12310c2`, `6011e07`); the store, lot sizes, charges and running jobs come with B2 and B9: [accounts-and-access](../completed/accounts/accounts-and-access.md) §4 |
| ACC-4 | **The market data API is reached only with a Cloudflare Access service token,** one per consuming application, created when each is connected. | the operator, 2026-10-29 | decided, not built: [feed plan](../market_data/next/feed-api-plan.md) |
| ACC-5 | **Sharing between users:** a user may share a result read-only with a named user, and may give a named user a copy of a strategy to edit (the copy is the receiver's; the original is untouched). **The admin can see every user's strategies and results** (was row 21). | the operator, 2026-10-29 (the admin's view is read-only: build) | partly built: a result shared read-only with a named user, and the admin's read-only, audited view of every user's strategies and results (A6, `11ec252`); strategy copies are B9's: [accounts-and-access](../completed/accounts/accounts-and-access.md) |

## 4. Deployment and the edge

| id | decision | since | status |
| --- | --- | --- | --- |
| DEP-1 | **Deployed on the operator's home VPS,** reached as `ssh beonedge` (Tailscale). | the operator, 2026-10-28 | release pipeline in place; not deployed |
| DEP-2 | **The subdomain is `strategyspace.beonedge.in`,** configured in Cloudflare the way the broker login service's was: a tunnel rule on `beus`, a DNS route, a host nginx site. | the operator, 2026-10-28 | templates in `release_manager/stacks/strategy_space/edge/`; not configured yet ([manual](../manual/containers-and-deployment.md) step 1) |
| DEP-3 | **The domain is behind Cloudflare Access,** like blackbox_trage's and env_home's. Google sign-in, with a policy of its own that admits the operator's and the teammate's emails (not the reusable **only me**, which also guards the broker login and the console, so adding the teammate there would open those too), and the app verifies Access's JWT as defence in depth (ACC-1). | the operator, 2026-10-28 (the policy and the JWT check: build, revised 2026-10-29 for the team) | not configured yet ([manual](../manual/containers-and-deployment.md) step 2) |
| DEP-4 | **The VPS layout follows the sibling stacks:** `/srv/dev_stack/STRATEGY_SPACE` for the stack, `/srv/backup/STRATEGY_SPACE` for rollbacks and logs, compose project `strategy_space`, container `ssp-app`, images `ssp-*`. | build, 2026-10-28 | in `paths.json`; the roots need the operator's sudo |
| DEP-5 | **Port 47450 on loopback,** the first free port after the broker login's 47440 (verified free 2026-10-28). | build, 2026-10-28 | in `paths.json`, compose and the nginx site |
| DEP-6 | **The stack is capped at 4 cores and 4 GiB in all,** half the box's cores, so a backtest never starves the session capture on the same box. No job runs during the F&O session (PRJ-6): bulk work and users' runs alike start after the close (was row 4; revised 2026-10-29 after PRJ-6). | build 2026-10-28; accepted by the operator 2026-10-29 | in the compose file for one container; split across four in [architecture](next/architecture.md) §6 |

## 5. Releases and CI

| id | decision | since | status |
| --- | --- | --- | --- |
| REL-1 | **Releases go through `release_manager/`, ported from env_home's,** which already deploys to this VPS: `status.sh` is the only script an operator runs, with `--do <op>` for a phone or an agent. | the operator, 2026-10-28 | in force: phase 0 |
| REL-2 | **GitHub CI.** Formatting, clippy and tests for the Rust crate, and checks for the dashboard, each skipping cleanly until its code exists; the release scripts' syntax, the path contract and the two `.env.example` files on every push. | the operator, 2026-10-28 | in force: `.github/workflows/ci.yml`, extended in A0 (`46b5c0e`) to six jobs: Rust, Python, dashboard, end to end, release scripts, images; runs on every push to the remote (REL-4) |
| REL-3 | **One published branch, `main`, kept linear, and the operator's git identity** (RULES.md rule 16); track branches are local, short-lived, landed by fast-forward and never pushed. | the operator, 2026-10-30 (was row 31) | in force: RULES.md rule 16; the tracks of [parallel-build](next/parallel-build.md) §5 |
| REL-4 | **The remote is `tamagami-hi/strategy_xspace` on GitHub, and the local folder is `~/PROJECTS/strategy_xspace`** (it was `stream_and_test`). The repository is **private** and stays so for now (was row 1), so the hostname may be written in the docs and the edge templates. Making it public is a new decision, and would first move the hostname out of git, as env_home's A10 does. | the operator, 2026-10-28 (was row 5); private: the operator, 2026-10-29 (was row 1) | in force: <https://github.com/tamagami-hi/strategy_xspace> |

## 6. The documents

| id | decision | since | status |
| --- | --- | --- | --- |
| DOC-1 | **The documents follow blackbox_trage's architecture:** grouped by what they are about (the platform in `plans/`, `manual/`, `completed/`, `reports/`; the market data library and each strategy in their own folders), each group with its own `decisions.md`, `questions.md` and `build-log.md`, and `next/` plans moved to `completed/` once built. | the operator, 2026-10-28 | in force: [docs/README.md](../README.md) |
| DOC-2 | **RULES.md holds every rule;** README.md is the project's page for readers on GitHub. | the operator, 2026-10-28 | in force |
| DOC-3 | **The backtest engine is a group of its own,** `docs/engine/`, beside the platform, the market data library and the strategies, with its own decisions, questions, build log, plans and references. | build, 2026-10-29 | in force: [docs/engine/](../engine/README.md) |
| DOC-4 | **Research is written down with its sources** in each group's `reference/`, and a plan cites the reference it rests on: the operator asked for the analytics to be researched properly before they are planned. | the operator, 2026-10-29 | in force: `docs/engine/reference/`, `docs/plans/reference/` |

## Replaced

| id | was | replaced | why |
| --- | --- | --- | --- |
| STK-3 | "Python for code strategies and analysis (the engine's PY-1), beside the Rust core it calls." | 2026-10-29, by STK-3 | The operator: no one writes Python strategies; Python is for analytics and charts only (the engine's ENG-2, PY-1). |
| STK-7 | "`ssp-worker` (Python strategies and analytics)" | 2026-10-29, by STK-7 | As STK-3: the worker runs only the analytics. |
| DEP-6 | "Bulk work (building the replay store) runs outside 09:00–15:45 IST unless the admin starts it; a user's own run may start at any time within the cap." | 2026-10-29, by DEP-6 | The operator's PRJ-6: no backtesting while the market is open, so neither the admin's bulk work nor a user's run starts during the session. |
| REL-3 | "One branch, `main`, and the operator's git identity (RULES.md rule 16)." | 2026-10-30, by REL-3 | Parallel tracks, to finish sooner: the operator approved row 31 as written ([parallel-build](next/parallel-build.md)). |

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
| **the platform** | this file | PRJ the platform, SAF safety, STK the stack, DEP deployment and the edge, REL releases and CI, DOC the documents |
| **the market data library** | [docs/market_data/decisions.md](../market_data/decisions.md) | SRC the source, CACHE the replay store, REP replay across days, SID security ids, BAR bars, STRM the stream |
| **each strategy** | `docs/strategies/<strategy>/decisions.md` | its own, chosen when its folder is made ([strategies/README.md](../strategies/README.md)) |

## 1. The platform

| id | decision | since | status |
| --- | --- | --- | --- |
| PRJ-1 | **A backtesting platform for algorithms trading the Indian stock market, with a strategy analytics dashboard, able to stream market data.** | the operator, 2026-10-28 | decided, not built: [the plan](strategy-space-plan.md) |
| PRJ-2 | **Two kinds of backtest:** second by second on the snapshot data tickvault downloads every second, and on OHLC data of various timeframes (1, 3, 5 minutes and so on). The market data side is SRC, REP and BAR in the [library's decisions](../market_data/decisions.md). | the operator, 2026-10-28 | decided, not built: phases 1 to 4 |
| PRJ-3 | **Structure, exploration and recorded decisions come before any implementation,** starting with a git repository. | the operator, 2026-10-28 | in force: phase 0 |

## 2. Safety

| id | decision | since | status |
| --- | --- | --- | --- |
| SAF-1 | **The platform places no orders and holds no broker credential** (RULES.md rule 1). The operator asked for backtests, analytics and streaming; any order path is a new decision. | build, 2026-10-28 | in force: no order code exists |
| SAF-2 | **The archive is read-only** (RULES.md rule 4, SRC-3). | the operator, 2026-10-28 | in force: mounted `:ro`; the release scripts never touch it |

## 3. The stack

| id | decision | since | status |
| --- | --- | --- | --- |
| STK-1 | **Rust is the primary backend** and drives the backtests. | the operator, 2026-10-28 | decided, not built |
| STK-2 | **The dashboard is served from the same image and port as the service,** as in env_home and blackbox_trage. Its framework is row 2. | build, 2026-10-28 | decided, not built: phase 5; the export's acceptance run expects `serving the dashboard from /app/ui/dist` |

## 4. Deployment and the edge

| id | decision | since | status |
| --- | --- | --- | --- |
| DEP-1 | **Deployed on the operator's home VPS,** reached as `ssh beonedge` (Tailscale). | the operator, 2026-10-28 | release pipeline in place; not deployed |
| DEP-2 | **The subdomain is `strategyspace.beonedge.in`,** configured in Cloudflare the way the broker login service's was: a tunnel rule on `beus`, a DNS route, a host nginx site. | the operator, 2026-10-28 | templates in `release_manager/stacks/strategy_space/edge/`; not configured yet ([manual](../manual/containers-and-deployment.md) step 1) |
| DEP-3 | **The domain is behind Cloudflare Access,** like blackbox_trage's and env_home's. The proposal is env_home's: Google sign-in and the account's reusable policy **only me**, and the app verifies Access's JWT as defence in depth. | the operator, 2026-10-28 (the policy and the JWT check: build) | not configured yet ([manual](../manual/containers-and-deployment.md) step 2) |
| DEP-4 | **The VPS layout follows the sibling stacks:** `/srv/dev_stack/STRATEGY_SPACE` for the stack, `/srv/backup/STRATEGY_SPACE` for rollbacks and logs, compose project `strategy_space`, container `ssp-app`, images `ssp-*`. | build, 2026-10-28 | in `paths.json`; the roots need the operator's sudo |
| DEP-5 | **Port 47450 on loopback,** the first free port after the broker login's 47440 (verified free 2026-10-28). | build, 2026-10-28 | in `paths.json`, compose and the nginx site |
| DEP-6 | **The app is capped at 4 cores and 4 GiB,** half the box's cores, so a backtest never starves the session capture on the same box. The budget is row 4. | build, 2026-10-28 | in the compose file |

## 5. Releases and CI

| id | decision | since | status |
| --- | --- | --- | --- |
| REL-1 | **Releases go through `release_manager/`, ported from env_home's,** which already deploys to this VPS: `status.sh` is the only script an operator runs, with `--do <op>` for a phone or an agent. | the operator, 2026-10-28 | in force: phase 0 |
| REL-2 | **GitHub CI.** Formatting, clippy and tests for the Rust crate, and checks for the dashboard, each skipping cleanly until its code exists; the release scripts' syntax, the path contract and the two `.env.example` files on every push. | the operator, 2026-10-28 | in force: `.github/workflows/ci.yml`; runs on every push to the remote (REL-4) |
| REL-3 | **One branch, `main`, and the operator's git identity** (RULES.md rule 16). | build, 2026-10-28, following blackbox_trage | in force |
| REL-4 | **The remote is `tamagami-hi/strategy_xspace` on GitHub, and the local folder is `~/PROJECTS/strategy_xspace`** (it was `stream_and_test`). The repository is **private**, the conservative reading of row 1 while the hostname is in the docs. | the operator, 2026-10-28 (was row 5); private: build | in force: <https://github.com/tamagami-hi/strategy_xspace> |

## 6. The documents

| id | decision | since | status |
| --- | --- | --- | --- |
| DOC-1 | **The documents follow blackbox_trage's architecture:** grouped by what they are about (the platform in `plans/`, `manual/`, `completed/`, `reports/`; the market data library and each strategy in their own folders), each group with its own `decisions.md`, `questions.md` and `build-log.md`, and `next/` plans moved to `completed/` once built. | the operator, 2026-10-28 | in force: [docs/README.md](../README.md) |
| DOC-2 | **RULES.md holds every rule;** README.md is the project's page for readers on GitHub. | the operator, 2026-10-28 | in force |

## Replaced

None yet.

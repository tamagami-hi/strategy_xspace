# Building in parallel: three tracks

**Status: proposed 2026-10-30 at the operator's request (Part 3 of that day's prompt), and approved as written the same day (row 31), with no memory cap (§5 item 6).** It splits what remains of [build-order](build-order.md), A3 to A7 and then Stage B, into three tracks that run at the same time, each in its own git worktree on a branch `track/<name>`, rebased on `main` and landed by fast-forward. That changed RULES.md rule 16 ("Commit to `main`") and the platform's REL-3 ("One branch, `main`"), which now read as [RULES.md](../../../RULES.md) and [decisions.md](../decisions.md) have them. The milestones, their deliverables, tests and evidence stay build-order's; this plan says who builds which part, in which order, and how three sessions share one repository.

**DATA handoff (2026-11-03):** B4's view/clock/matrix/derived-bar/warm-up/control part is built, reviewed and checked ([DATA build log](../../market_data/build-log.md#b4-datas-part-the-view-clock-and-derived-bars-2026-11-03)). B2 is next on handoff, then B10; neither starts in this close. ENGINE's B4 fills/runs and PRODUCT's replay sessions remain unfinished. The simulator plan stays in `next/`, and overall B4/Stage B are not closed.

**Five tracks from 2026-11-04 (the operator: finish Stage B today, in parallel in full):** `product`'s `python/**` and `tests/python/**` move to the track `analytics`, and its `ui/**` to the track `dashboard`, each with a worktree of its own and limited to those paths and `docs/`, so B7's Python part and B8 run beside B9. `product` keeps `crates/ssp-app/**` and everything else §2.3 lists.

## 1. What runs at once

[Build-order](build-order.md) §4 already lets A6 be built beside A3 to A5, and the data steps (B1, then B3, then B2) beside the engine. The operator added, on 2026-10-30, the self-contained parts of A4 and A5 (costs, results, metrics, the strategy document's parsing) beside A3, and the Python worker (B6) against [data-model](data-model.md) §3's fixed Parquet schema. Three tracks follow from that:

```
data     A3 ─────────────────────► B1 ─► B3         ║ gate ║   B4 (view, clock) ─► B2 ─► B10
engine   results, metrics, spec ─► A4 ─► A5         ║ gate ║   B4 ─► B5 ─► B7 (ssp-core)
product  A6 ─► B6 ─► A7 and the gate's evidence     ║ gate ║   B9 ─► B7 (ssp-app, Python) ─► B8
```

- **Stage A's gate stays the operator's** ([build-prompts](build-prompts.md) §2). B1, B3 and B6 are the Stage B steps the operator allowed before it. B2, B4, B5, B7, B8, B9 and B10 start only once the operator has read A7's evidence and said so.
- **A track has two stops:** the gate, and the end of its list. It stops there and reports, and the same prompt (§7) is sent again to go on.
- **B8 is last,** after B7, B9 and B10, as build-order §4 has it.
- **Three milestones are split between tracks, by files,** because their parts live in crates or modules different tracks own. B4's derived bars (BAR-3, in `view`, with their look-ahead tests) and the clock's seek and speed are `data`'s, which owns those modules, built first after the gate; its replay session in `ssp-app` (its `replay` module and [http-api](http-api.md) §7's routes) is `product`'s, built with B8; the rest of B4 is `engine`'s. B7's `ssp-core` part (the per-run metrics in full, `sweep`'s grids, draws, walk-forward splits and trial waves) is `engine`'s; its `ssp-app` part (the sweep and walk-forward jobs and routes, the trial ledger's rows, the hold-out's lock and spend) and its Python analyses and figures are `product`'s. B2's `ssp-core::store` is `data`'s; the `transcode` job's handler and the admin's storage routes in `ssp-app` are `product`'s, with B9. Each part writes its own section of the milestone in its build log, naming the other.

## 2. The tracks

Each track's tasks are in order. A task that waits on another track names the task it waits for, which must be on `main` first; a track never codes against another track's branch.

### 2.1 `data`: the market data library, and A3

**Milestones:** A3, B1, B3, then the gate, then B4's `view` and `clock` part, B2 and B10.

**A3's tasks** ([build-order](build-order.md) A3; its first task is what the other two tracks wait on, so it lands first, alone):

1. **The classifier and the names:** `ssp-core::exchange`, `ssp-core::tables` (A2's `SessionRow` and `HolidayRow` moved there, the other rows added, the one lookup of the row in force), `Underlying` as the folder's name (no `ALL`), `registry::key` (since E9 `instrument::key`, SID-8) spelled from the classifier and read without it, registration's `unclassified` list, and what `check decode` and `check register` print about names ([architecture](architecture.md) §2; [security-id-plan](../../market_data/completed/security-id/security-id-plan.md) §2, §3).
2. **Rule 15's leftovers from A1** (§6).
3. **The SENSEX day and the second golden registry** ([security-id-plan](../../market_data/completed/security-id/security-id-plan.md) §3, "The golden registries").
4. **`DayColumns`,** replacing `ChainDay` ([simulator](../../engine/next/simulator.md) §2).
5. **The clock,** over a day and across days, the next day prefetched within the job's budget.
6. **The view,** the look-ahead guard (rule 6).
7. **Greeks,** the expiry instant from the contract's exchange's session.
8. **The market table's rows** in registration.
9. **The catalogue** (`ssp-core::catalogue`, [http-api](http-api.md) §8) for the index chains and India VIX.
10. A3's docs commit.

**Then** B1 (the matrix files) and B3 (stocks, futures, VIX's attributes, both spots, the market table for every day, and the catalogue's futures and stocks), and **stop at the gate**. After it, B4's `view` and `clock` part, built 2026-11-03: multiple sources under B3's ids, derived bars and warm-up with their look-ahead tests ([simulator](../../engine/next/simulator.md) §2, §3 and §11), and one-day seek/speed controls (§7). Its interfaces are available to `engine`'s B4/B5 and `product`'s B8; this does not finish their parts. Next on handoff is B2 (`ssp-core::store`, filling the same chain/matrix day forms within the budget, evidence through a headless `ssp-app check` runner), then B10 (`ssp-feed` over archived days only, `GET /api/feed/v1/underlyings` among its routes).

**Owns:**
- `crates/ssp-core/src/` modules `exchange`, `tables`, `archive`, `registry`, `calendar`, `catalogue`, `clock`, `view`, `greeks`, `store`, `feed` (and `candles` for C1), with their tests under `tests/unit/core/<module>/`;
- `crates/ssp-feed/**`, `tests/unit/feed/**`, `tests/integration/feed/**`;
- the headless runners of the archive, the registry and the store in `ssp-app`: `crates/ssp-app/src/check.rs`, `register.rs` and any `check` runner it adds, with their tests: `tests/unit/app/register.rs` (which `register.rs` includes by `#[path]`), `tests/integration/app/check.rs` and `register.rs`, and the unit and integration test files of any runner it adds (`cli.rs`, which parses every subcommand, and `tests/integration/app/main.rs`, which lists every integration test module, are shared, §4);
- `tests/fixtures/**`, except `examples/` and `indicators/` (`engine`'s);
- `docs/market_data/**`; the feed's manual page, `docs/manual/feed-api.md` (B10).

**Needs:** from `product`, `ssp-core::access` and the role `ssp_feed` with its four grants (both A6), before B10. Nothing in Stage A.

**Migrations:** none planned; `0050` to `0059` are its numbers if one is ever needed.

### 2.2 `engine`: the backtest engine

**Milestones:** A4 and A5, then the gate, then B4 (all but its derived bars, the clock's seek and speed, and its replay session), B5 and B7's `ssp-core` part.

**Tasks** (A4's and A5's self-contained parts first, beside `data`'s A3):

1. **`results`** (A4): the files of [data-model](data-model.md) §3 written and read back (`ssp_schema` 1), each run's `.partial` folder renamed when complete, and the view of [analytics-worker](../../engine/completed/analytics/analytics-worker.md) §3 (`view.json`, `daily.parquet`, `trades.parquet`).
2. **`metrics`** (A4): the thin slice's rows of [analytics-plan](../../engine/next/analytics-plan.md) §2.
3. **`spec`, the document** (A5's parsing): its types (unknown fields refused), parameters, [strategy-spec](../../engine/next/strategy-spec.md) §9's codes, the JSON Schema of `GET /strategies/schema`, and the series and columns a document reads.
4. **`costs`** (A4), once `data`'s task 1 is on `main`: charges exact in nano-paise per component and rounded per day, brokerage plans, lot sizes by the contract's expiry, all from the `tables` rows for the underlying's exchange.
5. **`sim`** (A4), once `data`'s view (task 6) is on `main`.
6. **`adjust`** (A4), and A4's docs commit.
7. **The interpreter and `backtest::run`** (A5, [simulator](../../engine/next/simulator.md) §1), once `data`'s clock (task 5) is on `main`, and its refusal of what the catalogue cannot back (`RunError::NotBacktestable`, with `RunInput`'s catalogue) once `data`'s catalogue (task 9) is.
8. **A5's tests:** example A over fixture days built for it, in `tests/fixtures/examples/` with a generator of its own that calls tickvault's writer as `generate.py` does; the range entry, `E_ENTRY_WINDOW`, the after-run filters' class test; and, once `data`'s SENSEX day (task 3) and catalogue (task 9) are on `main`, the resolution per underlying, `E_UNDERLYING` and `W_NOT_BACKTESTABLE` (build-order A5). Then A5's docs commit.

**Then stop at the gate.** After it: B4 (the simulator in full, without `data`'s derived bars and clock controls or the replay session's `ssp-app` part), B5 (the builder in full, its indicators' oracle values in `tests/fixtures/indicators/`), and B7's `ssp-core` part (the per-run metrics in full; `sweep`, its trials in waves sharing each open day, [simulator](../../engine/next/simulator.md) §2).

**Owns:**
- `crates/ssp-core/src/` modules `results`, `metrics`, `spec`, `costs`, `sim`, `adjust`, `backtest`, `expr`, `sweep`, with their tests under `tests/unit/core/<module>/`;
- `tests/fixtures/examples/**` and `tests/fixtures/indicators/**`, each with its own generator and manifest;
- `docs/engine/**`, except `completed/analytics/analytics-worker.md` (`product`'s).

**Needs**, from `data`: task 1 before `costs`; tasks 5 and 6 before `sim` and the interpreter; task 9 before `backtest::run`'s refusal; tasks 3 and 9 before A5's resolution tests; B1 and B3 (on `main` before the gate) before B4's and B5's futures and stock legs; its B4 part (after the gate) before anything of B4 or B5 that reads derived bars. From `product`: nothing.

**Migrations:** none planned; `0060` to `0069` if one is ever needed.

### 2.3 `product`: the service, the dashboard and the worker

**Milestones:** A6, B6, A7 with Stage A's gate evidence, then the gate, then B9 (with B2's `ssp-app` part), B7's `ssp-app` and Python parts, and B8 (with B4's replay session).

**A6's tasks:**

1. **Accounts:** `ssp-core::access` (the Access JWT check), the development sign-in, login, sessions and CSRF, the admin seeded from the `.env`, creating a user, and `ssp-app admin reset-password` and `admin set-email`, whose commit to `cli.rs` waits until `data`'s task 1, which changes `cli.rs` first, is on `main`.
2. **The repository layer:** ownership, shares, the admin's read-only view.
3. **Jobs:** the queue, claims and leases, `NOTIFY`, the market-hours hold over the `tables` rows, `GET /market/status`, the job stream, `registry_check` queued at start and after each close.
4. **The feed's role** with its four grants ([architecture](architecture.md) §7).
5. **The admin's forms:** the risk-free rate and its reminder, holidays, brokerage plans.
6. **Strategies and versions,** once `engine`'s task 3 is on `main`.
7. **`GET /api/v1/market/underlyings`,** once `data`'s task 9 is on `main`.
8. **Runs:** creation and `422 not_backtestable`, the builder runner calling `backtest::run` once `engine`'s task 7 is on `main`, the analysis job queued when a run ends.
9. **The results routes** (once `engine`'s task 1 is on `main`) **and adjustments** (once its task 6 is). Then A6's docs commit.

**Then** B6 (the worker), against data-model §3 and analytics-worker §3 with views written by `engine`'s `results`, while A5 is not yet on `main`; then A7: the dashboard's minimal pages, `ssp-app check run` (which reads the admin rows from a file; A7 first designs that file's shape in architecture §2, rule 20), Vitest and Playwright, and Stage A's gate evidence on `beonedge` with `check run`'s `VmHWM`. **Stop at the gate.** After it: B9 (with B2's `transcode` job handler and storage routes), B7's `ssp-app` part and its Python analyses and figures (`python/ssp_worker/analyses/`), and B8 with B4's replay session.

**Owns:**
- `crates/ssp-app/**`, except `data`'s runners (`check.rs`, `register.rs` and any `check` runner `data` adds) and the shared `cli.rs` (§4);
- `crates/ssp-core/src/access/` and its tests; `tests/unit/app/**` and `tests/integration/app/**`, except `data`'s runners' tests (§2.1) and the shared `tests/unit/app/cli.rs` and `tests/integration/app/main.rs` (§4); `tests/integration/support/**`;
- `migrations/`, numbers `0003` to `0049`;
- `python/**` and `tests/python/**`; `ui/**`; `docker/**`; `.github/workflows/ci.yml`;
- `config/env.example` and `release_manager/stacks/strategy_space/.env.example`;
- `docs/plans/**` and `docs/manual/**`, except what §4 shares and the feed's manual page (`data`'s); and `docs/engine/completed/analytics/analytics-worker.md`.

**Needs:** from `data`, task 1 (before `cli.rs` and the `tables` rows) and task 9 (before A6's task 7), its B4 part (before B8's replay session), B2's `ssp-core::store` (before its `transcode` handler, with B9), then B10's `ssp-core::feed` (before B8's chain panel and charts); from `engine`, tasks 3, 1, 6 and 7 as A6's tasks name them, B7's `sweep` before B7's `ssp-app` part, and B4 before B8's replay session.

## 3. The interfaces fixed before either side codes

Each is fixed in the plan named here, now. A producer changes one only by correcting that plan in the same commit, landed before the change (rule 20), so the other tracks see it at their next rebase. "`data` 1" is `data`'s task 1 of §2.

| Interface | Producer | Consumers | Fixed in |
| --- | --- | --- | --- |
| **The exchange classifier:** `ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of}`; `Exchange::Nse` and `Bse` named `NSE` and `BSE`, each with its segment `NFO` or `BFO`, replacing A2's `calendar::market::Exchange`; the six indices' and `INDIAVIX`'s rows; every stock NSE's | `data` 1 | `engine` (`costs`), `product` (the forms, the routes) | [architecture](architecture.md) §2 |
| **The underlying's name:** `ssp_core::archive::layout::Underlying`, `Copy`, ordered by its name's bytes; `from_name(&str) -> Option<Underlying>` for capital letters and digits, 1 to 31 bytes; `name(&self) -> &str`; no list of names | `data` 1 | every track | [security-id-plan](../../market_data/completed/security-id/security-id-plan.md) §3 |
| **The admin rows:** `ssp_core::tables::{SessionRow, HolidayRow, LotSizeRow, ChargeRow, RiskFreeRateRow, BrokeragePlanRow}`, one field per column of their tables but the audit trail's (`source`, `note`, `description`, `verified_by`, `verified_at`, `entered_by`, `entered_at` and a holiday's `id`, which only the admin pages show, from Postgres), and the lookup of the row in force | `data` 1 | `engine` (`costs`), `product` (loads them) | [data-model](data-model.md) §2, [architecture](architecture.md) §2 |
| **The catalogue:** the object, its order, its reasons and their exact messages; `ssp_core::catalogue` builds it | `data` 9 | `product` (A6, A7), `engine` (`spec`, `backtest`) | [http-api](http-api.md) §8 |
| **A run's files and a view's files:** fills, trades, daily, equity, events, `metrics.json`, `run.json`, with `ssp_schema` 1; `view/` | `engine` 1 | `product` (routes, B6) | [data-model](data-model.md) §3, [analytics-worker](../../engine/completed/analytics/analytics-worker.md) §3 |
| **The strategy document, its validation and its JSON Schema** | `engine` 3 | `product` (A6, A7) | [strategy-spec](../../engine/next/strategy-spec.md), [http-api](http-api.md) §3 |
| **The run's entry point:** `ssp_core::backtest::run(input, progress, stop)`, its input, summary and errors | `engine` 7 | `product` (the runner, `check run`) | [simulator](../../engine/next/simulator.md) §1 |
| **The day form and the budget:** `DayColumns`, two open days per job, 384 MiB | `data` 4 | `engine` (`sim`, sweeps), `product` (replays) | [simulator](../../engine/next/simulator.md) §2, [architecture](architecture.md) §6 |
| **B4 DATA interfaces, built:** `Clock<S: Opens>`/`Sources`/`Arc<SourceDays>`, `MatrixDay`, `View<D: Holds>`/`MatrixSnapshot`, `PriceSeries`/tracked derived bars/`warm_up`, and one-day `Replay`/`Speed`/`Moved` | `data` B4 | `engine` (matrix execution and B5 indicators), `product` (replay session) | [simulator](../../engine/next/simulator.md) §2, §3, §7; [approved close evidence](../../market_data/reports/2026-11-03/b4-data.md) |
| **The market table:** `market/daily/<UNDERLYING>.parquet`, its columns and types | `data` 8 | `product` (B6, B7's Python part) | [analytics-plan](../../engine/next/analytics-plan.md) §1 |
| **The feed's role:** `SELECT` on `risk_free_rates`, `market_sessions`, `lot_sizes` and `charge_rates` | `product` 4 | `data` (B10) | [architecture](architecture.md) §5, §7 |
| **The Access check:** `ssp_core::access` | `product` 1 | `data` (B10) | [accounts-and-access](../../completed/accounts/accounts-and-access.md) §2, §6 |

The clock's and the view's calls are described as built in simulator §2 and §3 (A3 and B4 DATA), with the data-time controls in §7. The new row fixes DATA's interfaces only: `engine` still owns fills/runs and the interpreter, `product` the replay session, publication and seek reset. The store's interface arrives with B2, not this close.

## 4. The files every track touches: who edits each, and when

**The landing turn.** A shared file is edited only in a commit made on a fresh rebase onto `main` and landed at once, before the track's next commit (§5). If `main` moves before the fast-forward, the track rebases again. A conflict in a shared list (lines of modules, dependencies, index rows) keeps every line, in order; nothing else in a shared file is another track's to change.

| File | Who edits it | When |
| --- | --- | --- |
| `CLAUDE.md` | each track adds the one line of "Where the project stands" for each milestone (or milestone part) it finishes, and moves that heading's date; nothing else, unless the operator changes a rule or a decision | the milestone's docs commit |
| `README.md` | the track whose milestone changes what it describes (the layout, Getting started) | the milestone's docs commit |
| `docs/README.md` | each track: only the rows of the documents it adds, moves or adds sections to | the milestone's docs commit |
| `docs/market_data/README.md` | `data` | its docs commits |
| `docs/engine/README.md` | `engine`; `product` adds the lines for B6 and B7's Python part | its docs commits |
| `docs/code-checks.md` | each track at its milestone, rewriting it whole: once the milestone's last code commit has landed on `main`, it rebases on `main`, runs the sweep at that HEAD and records as the fingerprint what the record's command prints there; it rewrites the header and every table from that sweep, and the prose of its own modules' sections; another track's prose is kept as it is; on a rebase conflict in it, the track takes `main`'s version and rewrites only its own changed modules, the fingerprint and the totals, measured at the rebased HEAD | the milestone's docs commit |
| **The build logs** | the market data library's: `data`; the engine's: `engine`, and `product` for B6 and B7's Python part; the platform's: `product`. A milestone's section is appended to its group's log, never inserted; the lines at the top of a log are never edited | the milestone's docs commit |
| `architecture.md`, `build-order.md`, `build-prompts.md` | each track: only the rows and sentences about its own modules and milestones, and its milestone's entry in a status line | the docs commit, or first when its code depends on it (rule 20) |
| the decisions and questions files | whoever the operator answers, the same day; a new question row takes the next free number on `main`, renumbered at a rebase if another track took it first | when it arises (rule 18) |
| another track's plan or decisions file, where this track's work must be written: the section of a plan that fixes or describes this track's interface or module (§3's last column, and simulator §3 and §8 for the view and Greeks), the status of a decision this track builds (ENG-7 and ENG-9 at A3, PRJ-9 by every track), and, with a question row this track adds, every "next row" sentence (the three questions files, build-prompts §1 item 8, architecture §9, build-order §5, `docs/README.md`) and CLAUDE.md's "Open questions" | this track, and only those lines, even where a row above says otherwise; the file's owner edits the rest | the commit that needs it, landed alone on a fresh rebase: before the code that depends on it (rule 20), with the row it adds, or in the milestone's docs commit |
| `Cargo.toml`, `crates/ssp-core/Cargo.toml`, `crates/ssp-core/src/lib.rs` | any track, in the commit that first needs the line (a dependency, a `pub mod`) | that commit, landed alone and at once |
| `Cargo.lock` | never by hand: `cargo` writes it in the commit that changes a manifest; at a rebase conflict, take `main`'s and run `cargo check --workspace --all-targets` | with the manifest |
| `crates/ssp-app/Cargo.toml`, `crates/ssp-feed/Cargo.toml` | `product`'s and `data`'s, each its own | any commit of its owner's |
| `crates/ssp-app/src/cli.rs`, `main.rs`, `lib.rs`, `tests/unit/app/cli.rs` and `tests/integration/app/main.rs` (every subcommand is parsed and started there, and every integration test module listed) | the track adding or changing a subcommand, a module or a test module: `data` its `check` runners and their tests (A3's task 1 first, for the names), `product` the rest | that commit, landed alone and at once |
| `migrations/` | `product` (`0003` to `0049`); `data` (`0050` to `0059`) and `engine` (`0060` to `0069`) only if one ever needs a migration, which none plans, since every table is in `0001_init.sql`; a landed number never moves | the commit that needs it |
| `config/env.example`, the stack's `.env.example` and architecture §8 | the track that adds a variable: all three in one commit (CI compares the two files) | that commit, landed alone |
| `.gitignore`, `.dockerignore` | `data` (A3's second golden registry needs its own negation line); any other change by the landing turn | that commit |
| `docs/manual/underlyings.md` | `product` (A6, the dashboard's route); `data` at B10 (the feed's) | the docs commit |
| `docs/manual/containers-and-deployment.md` | `product`; `data` only its sections on its `check` runners | the docs commit |

## 5. The mechanism

1. **Approval first:** done. The operator approved row 31 as written on 2026-10-30, and rule 16 and REL-3 say so.
2. **One worktree per track**, inside the operator's checkout under `.temp/`, which git and docker already ignore, so no new hidden folder is added (RULES.md "Scratch space"):

   ```bash
   git -C /home/nethunter07/PROJECTS/strategy_xspace worktree add .temp/worktrees/<name> -b track/<name> main
   ```

   A track works only in its worktree. Its scratch is `.temp/<name>/` inside that worktree, its `target/` is the worktree's own, and it runs `npm ci` (in `ui/`) and `uv sync` (in `python/`) there once.
3. **Commits** go to `track/<name>`, one per task, each passing `cargo test --locked` (and the Python or dashboard tests it touches), with the operator's identity only, as rule 16 says.
4. **Landing, after every task:** `git -C <worktree> rebase main`, `cargo test --locked` again, then from the operator's checkout `git -C /home/nethunter07/PROJECTS/strategy_xspace merge --ff-only track/<name>`. A fast-forward that fails means another track landed first: rebase and land again. Then record the landing in the progress ledger (RULES.md "The progress ledger"). `main` never holds a merge commit, and nobody rewrites `main`.
5. **The operator's checkout** stays on `main` with a clean tree while tracks run; only landings change it. **The operator pushes `main`; no branch `track/*` is ever pushed.**
6. **Checks:** each track runs RULES.md's sweep once per milestone in its worktree. On `falcon` (22 cores, 15 GiB) `CARGO_BUILD_JOBS` stays at cargo's default, with no memory cap (the operator, 2026-10-30): a build or test killed for memory (OOM, signal 9) is retried once and reported, and if the retry is killed too, the track reports it and waits while the operator frees memory. The test database `ssp-test-postgres` (127.0.0.1:54329) is shared: every test makes its own database and its own feed role, and nobody removes the container while any track runs.
7. **Reviews and evidence:** each milestone is reviewed once (RULES.md "Doing each thing once") at its track's HEAD. Evidence on `beonedge` runs as [build-prompts](build-prompts.md) §1 item 7 says, one `ssp-check-<milestone>` container at a time across all tracks.
8. **Ending:** when a track's last milestone has landed, `git -C /home/nethunter07/PROJECTS/strategy_xspace worktree remove .temp/worktrees/<name>` and `git -C /home/nethunter07/PROJECTS/strategy_xspace branch -d track/<name>` (which refuses a branch not fully landed). A track's notes live in its worktree's `.temp/`, which `worktree remove` deletes, so before it runs, anything still open goes into the build log or a question row, and the notes are archived as RULES.md "Scratch space" says.

## 6. Rule 15's leftovers, in A3's track

A1 left two names in `ssp-core::archive` that nothing in `src` reads (rule 15), carried by A1a and A2: **`FrameRefusal::ALL`**, which no code reads at `5073e0e`, and **`FrameRef.sequence`**, written by the merge's `frame_refs` and read only by `tests/unit/core/archive/order.rs`. They are `data`'s A3 task 2: both are removed, since no milestone plans a reader for either (`FrameEntry.sequence` stays: the scan counts sequence resets with it), and the order test names the frame it keeps by its `entry`.

## 7. The prompts

Send all three at once (the operator approved row 31 on 2026-10-30); send one again to resume its track after a stop. Once every track has stopped at the gate, send the stage gate's prompt, last below. Each finds where its track stands from `git log` and the build logs (build-prompts §1 item 2).

**If one session cannot run three tracks at once,** its report says so. Then the operator gives each track its own session:

1. Create the three worktrees as §5 item 2 says, unless they already exist (`git worktree list` shows them):

   ```bash
   cd /home/nethunter07/PROJECTS/strategy_xspace && for t in data engine product; do git worktree add .temp/worktrees/$t -b track/$t main; done
   ```

2. Open one Kiro session in each folder: `.temp/worktrees/data`, `.temp/worktrees/engine` and `.temp/worktrees/product`.
3. Paste that track's prompt below into its session. Each session works only in its own folder, and lands on `main` from the operator's checkout as §5 item 4 says.

**`data`:**

```text
Build track data of docs/plans/next/parallel-build.md, from where it stands to its next stop, in worktree .temp/worktrees/data on branch track/data, landing each task on main as its §5 says. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report at the stop.
```

**`engine`:**

```text
Build track engine of docs/plans/next/parallel-build.md, from where it stands to its next stop, in worktree .temp/worktrees/engine on branch track/engine, landing each task on main as its §5 says. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report at the stop.
```

**`product`:**

```text
Build track product of docs/plans/next/parallel-build.md, from where it stands to its next stop, in worktree .temp/worktrees/product on branch track/product, landing each task on main as its §5 says. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report at the stop.
```

**The stage gate** (once every track has stopped at the gate; one session, in the operator's checkout):

```text
Run the stage gate of docs/plans/next/parallel-build.md on main in the operator's checkout: every track has stopped at the gate. Once, at main's HEAD, run RULES.md's whole sweep, coverage and the Playwright journey, and check every milestone's review checklist (its Delivers, Tests and Evidence in build-order) again on main. Then ask me to push; once I have, read CI for that exact HEAD with gh, read-only, and write the gate report with both results in docs/reports/<date>/. Follow the standing orders in docs/plans/next/build-prompts.md §1. Report; I close the gate.
```

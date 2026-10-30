# The build order

**Status: written 2026-10-29 for the coding agent that builds StrategySpace in one pass (PRJ-5), and revised the same day for the operator's later answers (PRJ-6, PRJ-7, ACC-5, the engine's ENG-2, ENG-8, SPEC-4, SIM-3, PY-1, PY-2, ANA-6, ANA-7, the market data library's BAR-4, FEED-3), and again after two readiness reviews the same day. A0, A1 and A2 are built (2026-10-29 and 2026-10-30; [the platform's build log](../build-log.md) A0, [the market data library's build log](../../market_data/build-log.md) A1 and A2; A2's `beonedge` evidence is pending); A3 is next.** It turns the plans into milestones, each with what it delivers, the tests that must exist before it is done, the evidence that closes it, and the documents it updates. The operator wants as much of the whole application as possible, as soon as possible; so the order builds **one thin slice end to end first** (a NIFTY short straddle, written in the builder, run from the dashboard, its results on screen), then widens every part of it, then adds what waits on the operator.

## How to use this

- **Read first:** what [build-prompts](build-prompts.md) §1 item 1 lists.
- **One milestone at a time, in order,** except where §4 says two may overlap. One commit per task inside a milestone (rule 16), each compiling and passing on its own.
- **A milestone is done** when its tests exist and pass, its evidence is recorded in the group's `build-log.md` with real numbers and the command that produced them (rule 19), and every document it touches describes the code (rule 21). Report the evidence; the operator closes a gate (rule 10).
- **When a plan is wrong or silent:** [build-prompts](build-prompts.md) §1 item 8.
- **Never:** an order path (rule 1); a deploy, an export or a sudo unasked (rule 2); a read of the `.env` (rule 3); a write to the archive or to tickvault's live folder (rule 4); a filled gap or a repaired frame (rule 5); a look-ahead (rule 6); an invented default (rule 7: no charge, lot size, slippage, risk-free rate or holiday is made up); an unscoped docker command on the VPS (rule 8). **Measurements on `beonedge` run only when tickvault is idle** (PRJ-6): before 09:00 IST, after that day's file is in the archive, or on a weekend or holiday, in the throwaway container of [build-prompts](build-prompts.md) §1 item 7, with the `ssp-app check` runners of [architecture](architecture.md) §2.

## 1. Stage A: the thin slice

Goal: the operator signs in, writes the NIFTY short straddle of PRJ-7 in the builder (the spec's example A: the ATM call and put sold, 25% leg stop-losses, one re-entry at cost, the overall MTM stop, the entry at 09:20 and the exit at 15:15 set in the timing fields), runs it over every archived NIFTY day whose strike axis is trusted (schema-1 days are left out and listed, row 28), reads its trades and headline metrics on the dashboard, and changes its slippage percentage and a VIX rule on the result without running it again. Everything in Stage A is the narrowest version that is still correct; Stage B widens it.

### A0. The workspace and CI

- **Delivers:** the Cargo workspace (edition 2024, `rust-toolchain.toml` at 1.98) and the three crates of [architecture §2](architecture.md) (`ssp-core`, `ssp-app`, `ssp-feed`) with the crates of its toolchain table; `python/` with `pyproject.toml`, `uv.lock` and the `ssp_worker` package's skeleton; `ui/` scaffolded (`.nvmrc` 24, npm, Vite, React, TypeScript, TanStack Router and Query, [dashboard](dashboard.md) §1); the test layout of RULES.md rule 12 (`tests/unit/<crate>/<module>.rs` by `#[path]`, `tests/integration/<crate>/`, `tests/python/`, `ui/tests/`); `migrations/0001_init.sql` (every table of [data-model](data-model.md) §2) and `0002_seed_costs.sql` (its seed table); `docker/app.Dockerfile` (`ssp-app` serving `ui/dist`), `docker/worker.Dockerfile` (the analysis package and its libraries), `docker/feed.Dockerfile`, each running as uid 10001 and printing its acceptance lines when started with no configuration. **CI** (`.github/workflows/ci.yml`, extended): Rust (`cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` with a `postgres:17-alpine` service for the integration tests, `cargo llvm-cov`), Python (`uv run ruff check`, `uv run pytest --cov`), the dashboard (`npm ci`, typecheck, Vitest, build, Playwright against `ssp-app` with the Postgres service and `SSP_DEV_ACCESS_EMAIL`), the release scripts (`bash -n`, `shellcheck` at error severity until C3), the three images (build, acceptance lines, uid not root), and the two env examples compared; each job switched on by its files' existence.
- **Tests:** CI green on an empty-but-wired workspace; each image starts unconfigured, prints its lines, stays up, and runs as a non-root user.
- **Updates:** [README.md](../../../README.md) layout, `config/env.example` and the stack's `.env.example` (CI compares them).

### A1. The archive reader, index chains

- **Delivers:** `ssp-core::archive` for the index chain file: framing, schema 1 (header axis) and schema 2 (per-frame axis), `.pN` segments merged by the one timestamp rule of [tickvault-archive](../../market_data/reference/tickvault-archive.md) (shared by the live path later), streaming zstd, a timestamp index, validation that refuses a frame whose 31 vectors disagree in length or whose axis is not strictly ascending; **a schema-1 index day is marked `axis_untrusted`**, and a schema-1 frame whose vectors differ in length from the header's axis is refused (row 28: tickvault found schema-1 axes wrong on some days); `ssp-app check decode` ([architecture](architecture.md) §2).
- **Fixtures:** generated **once, offline,** by a committed script (`tests/fixtures/generate.py`) that calls **tickvault's own writer** (`backend/app/bin_codec/writer.py`) for schema 2, and a port of tickvault's own test builder (`backend/tests/test_index_frame_axis.py`) for schema 1, which its writer no longer produces. The script records tickvault's commit hash beside the files; the bytes are committed, so CI never needs `market_data_dwndr` and the fixture does not come from this reader's belief (rule 12). Plus hand-broken copies for each refusal.
- **Evidence:** `ssp-app check decode` over every index chain file on `beonedge` (container `ssp-check-a1`, uid 10001, the archive read-only, `--network none`, while tickvault is idle); per file, the frame count and first and last timestamps match tickvault's `scan.py`; the decode rate per day; the list of schema-1 days, now `axis_untrusted`.

### A2. The registry and the calendar, for index chains

- **Delivers:** `ssp-core::registry` (the canonical keys of [security-id-plan](../../market_data/next/security-id-plan.md) §2, dense ids, the append-only file under `/app/data/registry/`, tickvault's header rate kept as `tickvault_rate` and never used, ENG-8) and `ssp-core::calendar` (days present per source, each file's expiry from its header, DTE in calendar days (ENG-9), each index day's axis trust, the session in force from `market_sessions`, whether the market is open now from the session and `exchange_holidays`, PRJ-6); the registration of archived days in archive order, a function `ssp-app` calls (`ssp-app check register`, [architecture](architecture.md) §2), which A6 queues as the `registry_check` job (§3).
- **Tests:** the same archive always yields the same ids; a rebuild reproduces the saved registry ([security-id-plan](../../market_data/next/security-id-plan.md) §3 says how); a new key gets the next id and no old id moves; "open now" across an open, a close, a weekend, a listed holiday and the session changes of 2026-08-03 and 2026-12-07 (a test clock); at the operator's request (2026-10-30), a golden `registry.v1.log` built from the fixtures, which reads, which a rebuild reproduces but for the header's `created_unix_ms`, and whose torn last record and bad CRC are handled as security-id-plan §3 says.
- **Evidence** (the operator's request, 2026-10-30): every archived index chain day registered on `beonedge` in container `ssp-check-a2` while tickvault is idle, the registry on a tmpfs: the ids per underlying and kind, the registry's bytes, the wall time, the container's peak memory, and whether the rebuild check reproduced it.

### A3. The clock, the view, Greeks

- **Delivers:** `clock` over one day and across days (straight from the archive; the store comes in B2), `view` (the chain at *t*, the spot from the chain file per SRC-6), `greeks` (ENG-7: Black-76 through `blackscholes`, the forward from put-call parity, IV by `calc_rational_iv`; the rate from `risk_free_rates` in force on the day, ENG-8; time to expiry in calendar time from each frame's own `timestamp_unix_ms`, ENG-9); `registry_check` now also writes each day's row of the market table `market/daily/<UNDERLYING>.parquet` ([data-model](data-model.md) §3).
- **Tests:** look-ahead at the second, at the day's end and across days (rule 6); a gap second is a gap; Greeks against published Black-76 values to the precision `f32` allows; IV undefined where the plan says, never a number; a day with no risk-free rate row in force has no IV and no Greeks.

### A4. The simulator and the views, minimal

- **Delivers:** `sim` with market intents, SIM-1's fill at the touch of *t + 1*, SIM-2's slippage line (against the LTP, the mid stored beside it), positions, intraday square-off, P&L in paise (SIM-5); `costs` reading the admin tables with the seeded, unverified rows ([the reference](../reference/indian-market-costs-and-contracts.md)); charges exact in nano-paise per component and rounded per day as [simulator](../../engine/next/simulator.md) §6 says, and the brokerage plan when the run names one; `results` writing the Parquet files of [data-model](data-model.md) §3, fills without the percentage (SIM-3), the equity curve per minute plus fill seconds, and the daily table with the values a view filters on; `adjust` applying a view (the slippage percentage with charges recomputed, every fill, entries only or exits only, SIM-3; the VIX, DTE and weekday filters) to stored results ([simulator](../../engine/next/simulator.md) §10); `metrics` for the thin slice's rows of [analytics-plan](../../engine/next/analytics-plan.md) §2's metric table (the table marks them).
- **Tests:** the charge arithmetic reproduces the reference's worked example (₹62.0251 unrounded) and its rounded day total; fill timing; determinism (the same inputs give byte-identical Parquet); the percentage moves no decision (a run read at 0% and 5% has identical fills and stop levels); a run with no brokerage plan says "excl. brokerage".

### A5. The builder, minimal

- **Delivers:** `spec` and its interpreter for **everything example A of [strategy-spec-examples](../../engine/next/strategy-spec-examples.md) uses**: the instrument, `timing.entry` at a time or within a range, `timing.exit_time` and `no_reentry_after` (SPEC-4), the filters (DTE, weekdays, VIX, excluded dates) as the base view for an intraday strategy, legs chosen by `StrikeType` (ATM, ITM n, OTM n) and `ExactStrike` with their `selection_price` and `on_unresolved_leg`, leg stop-loss and target in points and percent with `check_on`, re-entry at cost, the overall MTM stop, parameter references (`{"param":…}`) to the declared `parameters`, `slippage.pct_of_premium`; and the run's validation of the document's series against its `data_mode` (`E_SERIES_FOR_MODE`, `E_BAR_TIMEFRAME`) ([strategy-spec](../../engine/next/strategy-spec.md)).
- **Tests:** example A, evaluated over two fixture days, gives the fills written by hand in the test; a range entry enters at the first second its condition holds and not at all when it never does; a waiting entry with `at` is refused (`E_ENTRY_WINDOW`); **an intraday fixture strategy's VIX and DTE filters applied after the run give exactly the metrics of the same filters inside it** (ANA-6, the class test; moved here from A4 because it needs the interpreter).

### A6. The service, minimal

- **Delivers:** `ssp-app` with migrations and seeds, the Access JWT check and the development sign-in (`SSP_DEV_ACCESS_EMAIL`), the app login and sessions, the admin seeded from the `.env` and a page to create a user ([accounts-and-access](accounts-and-access.md)); strategies saved as versions; runs (with `data_mode`, `bar_timeframe`, the fill model, capital, the brokerage plan) queued as jobs and run by the builder runner once `registry_check` covers their range (the `registry_check` job itself, queued at `ssp-app`'s start and after each close, calls A2's registration), with **the market-hours hold** (PRJ-6: nothing claimed during the session, a running job requeued at the open, `GET /market/status`); the base view written when a run ends and adjustments applied in the request (`POST /runs/{id}/adjustments`, each new one a trial); progress over server-sent events; the results routes with `?adjustment` ([http-api](http-api.md)); the admin's risk-free rate entry and its stale reminder, `exchange_holidays` and brokerage plans (plain forms are enough here).
- **Tests:** every route refuses without both the Access JWT and the session, and refuses a mismatched email; a user never reads another's strategy or run; a job left by a crash is claimed again after its lease; with a test clock inside the session, a run waits and one running at the open is requeued; an adjustment records one trial and the same settings again record none.

### A7. The dashboard, minimal

- **Delivers:** login; the builder form for A5's features (the entry switch, at a time or within a range); run setup; the jobs list with held jobs; the results page (headline tiles with sample sizes, equity and underwater, daily P&L, the trade list filtered by DTE 0–6 and weekday) and its adjustments panel (slippage percentage, VIX above or below a value, DTE, weekdays) ([dashboard](dashboard.md)); the market-hours banner.
- **Tests:** Vitest for the forms and the panel; one Playwright journey: sign in, build the straddle, run it, read its trades, apply a VIX rule and a slippage percentage, see the tiles change with no new run.
- **Evidence (Stage A's gate):** `ssp-app check run` with example A over every archived NIFTY day whose axis is trusted, on `beonedge` in container `ssp-check-a7` while tickvault is idle: its wall time, the numbers it reports under its base view and under one adjustment, and the days it left out; written to the platform's build log. No deploy is needed (that is C3).

## 2. Stage B: widen every part

Each step widens one part to its plan in full. B1 to B3 widen the data; B4 to B7 the engine; B8 to B10 the product.

| Step | Widens | To the whole of | Evidence |
| --- | --- | --- | --- |
| B1 | the reader | the stock matrix (L5) and the index F&O matrix, header-axis segments | every archive file decodes; counts match tickvault's scan |
| B2 | the store (after B3: it keys columns by the ids B3 assigns) | [replay-store-plan](../../market_data/next/replay-store-plan.md): transcoder, mmap reader, manifest, budget and eviction (CACHE-2, CACHE-3), `transcode` jobs after each close and on the admin's request, held during the session (PRJ-6) | the plan's §4 targets measured on `beonedge`, each with its command; the block length and codec chosen from measurements |
| B3 | the registry (before B2) | stocks, stock and index futures, VIX, both index spots (SRC-6), Kite tokens as attributes; the market table's rows for every archived day | ids stable across a rebuild of the whole archive; a market-table row for every archived index day |
| B4 | the simulator | [simulator](../../engine/next/simulator.md) in full: limit and stop intents, the other fill models, positional and BTST holds (their filters inside the run), expiry settlement, derived bars (BAR-3), the replay session (ENG-5) with a strategy refused during the session | look-ahead tests at every boundary the plan lists |
| B5 | the builder | [strategy-spec](../../engine/next/strategy-spec.md) in full: every strike rule of SPEC-1 including the chain pick, overall risk, trailing, every re-entry, momentum, range breakout, the expression language and its indicators, every filter including regimes | each worked example of the spec reproduces its hand-written fills |
| B6 | the analytics worker | [analytics-worker](../../engine/next/analytics-worker.md): the `ssp_worker` supervisor and child, the `analysis` job queued after every run, sweep, walk-forward and adjustment (PY-2), the views Rust writes for it, the market-hours check, the limits | an analysis is queued exactly once per finished run and per new adjustment; the child reads nothing but its view, the market table and `job.json`; the same view analysed twice gives a byte-identical report |
| B7 | analytics | [analytics-plan](../../engine/next/analytics-plan.md): the full Rust per-run set, recomputed for every view; sweeps (grid and random over declared parameters, each trial a run) and walk-forward with the trial ledger by family (VAL-1, adjustments counted); the hold-out's lock and spend (VAL-3); the Python analyses and their figures | each statistic checked against its reference implementation on a fixed series, within the stated tolerance |
| B8 | the dashboard (after B7 and B9, whose routes its pages use) | [dashboard](dashboard.md) in full: the chain panel and chain pick, the adjustments panel in full, the parameters section and the hold-out controls, sharing and "shared with me", the replay viewer at 1x–60x with at most three updates a second, sweep heatmaps, the analytics pages, compare, admin | Playwright journeys for each page |
| B9 | accounts | [accounts-and-access](accounts-and-access.md) in full: admin pages for users, a user's work read-only, storage, lot sizes (with the `fo_mktlots.csv` import), charges, brokerage plans, sessions and market events, the risk-free rate and its reminder (ENG-8), exchange holidays (PRJ-6), jobs; sharing and copies (ACC-5); the audit log; rate limits | the security tests of that plan, the sharing table among them |
| B10 | the feed | [feed-api-plan](../../market_data/next/feed-api-plan.md): `ssp-feed`, archived days and today's session from tickvault's live files, followed as they are written (FEED-3), today's OHLC derived from those seconds in memory only (FEED-4), its read-only database role for the rates, and its manual in `docs/manual/` | every documented example request answers as documented; today's file is read to its last complete frame while tickvault writes it, without a write or a lock on tickvault's side |

## 3. Stage C: what waits on the operator

| Step | Waits on | Delivers |
| --- | --- | --- |
| C1 | tickvault writing its candle files (BAR-4: one file per day) | the `candles` reader, built here against the real files, OHLC mode and the hybrid mode (ENG-3, ENG-4) per [candles-plan](../../market_data/next/candles-plan.md) |
| C2 | the operator asking for it (ANA-7: a later feature) | return on the margin the positions blocked (SPAN and exposure), with the exchanges' daily SPAN files as a new source |
| C3 | the operator's request (rule 2) | `release_manager/` extended per [architecture §7](architecture.md) (its first deploy stops and removes the `ssp-placeholder` container before `ssp-app` binds 47450); an export; the operator's deploy behind Access ([manual](../../manual/containers-and-deployment.md)) |

## 4. What may overlap

```
A0 ─► A1 ─► A2 ─► A3 ─► A4 ─► A5 ─┐
 └──────────► A6 (auth, db, jobs) ─┼─► A7 ─► Stage B
                                   │
B1 ─► B3 ─► B2  (data)             │   B4 ─► B5 ─► B6 ─► B7   (engine)
B9 and B10 after B3 and B2; B8 last, after B7 and B9.
```

A6 needs nothing from A1 to A5 until it runs a job, so it may be built beside them. In Stage B, the data steps and the engine steps touch different modules and may alternate.

## 5. Done, for the whole build

- Every milestone's tests pass and its evidence is in a build log with real numbers.
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `ruff check`, `pytest`, the dashboard's typecheck, tests and build, and `./release_manager/status.sh --do validate` all pass (RULES.md "Verification").
- Coverage at or above 80% for Rust, Python and the dashboard, and the areas rule 12 names tested whatever the coverage says.
- Every document describes the code; every plan built is moved from `next/` to `completed/` with its commits.
- Row 28 is open with its conservative reading built in (schema-1 index days left out unless asked for); any question the build meets is recorded from row 29 with its conservative reading.

# The build order

**Status: written 2026-10-29 for the coding agent that builds StrategySpace in one pass (PRJ-5). Nothing is built.** It turns the plans into milestones, each with what it delivers, the tests that must exist before it is done, the evidence that closes it, and the documents it updates. The operator wants as much of the whole application as possible, as soon as possible; so the order builds **one thin slice end to end first** (a NIFTY short straddle, written in the builder, run from the dashboard, its results on screen), then widens every part of it, then adds what waits on the operator.

## How to use this

- **Read first, in this order:** [RULES.md](../../../RULES.md); [CLAUDE.md](../../../CLAUDE.md); the three decisions files ([platform](../decisions.md), [market data](../../market_data/decisions.md), [engine](../../engine/decisions.md)) whole; the three questions files; [architecture.md](architecture.md); then the plan each milestone names.
- **One milestone at a time, in order,** except where §4 says two may overlap. One commit per task inside a milestone (rule 16), each compiling and passing on its own.
- **A milestone is done** when its tests exist and pass, its evidence is recorded in the group's `build-log.md` with real numbers and the command that produced them (rule 19), and every document it touches describes the code (rule 21). Report the evidence; the operator closes a gate (rule 10).
- **When a plan is wrong,** the code wins only after the plan is corrected in the same change (rule 20). When a plan is silent, take the conservative reading, add a question row, and keep going (rule 18).
- **Never:** an order path (rule 1); a deploy, an export or a sudo unasked (rule 2); a read of the `.env` (rule 3); a write to the archive (rule 4); a filled gap or a repaired frame (rule 5); a look-ahead (rule 6); an invented default (rule 7); an unscoped docker command on the VPS (rule 8).

## 1. Stage A: the thin slice

Goal: the operator signs in, writes a NIFTY short straddle in the builder, runs it over every archived NIFTY day, and reads its trades and headline metrics on the dashboard. Everything in Stage A is the narrowest version that is still correct; Stage B widens it.

### A0. The workspace and CI

- **Delivers:** the Cargo workspace and the four crates of [architecture §2](architecture.md); `python/` with `pyproject.toml` and `uv` lockfile; `ui/` scaffolded (Vite, React, TypeScript, the router and the query library of [dashboard](dashboard.md)); `migrations/0001_init.sql`; the three Dockerfiles (`ssp-app` serving `ui/dist`, `ssp-worker` with the `ssp` module built by maturin, `ssp-feed`), each running as uid 10001 and printing its acceptance lines when started with no configuration; CI's jobs switched on by the files' existence (Rust, Python `ruff` and `pytest`, the dashboard, the release scripts, the images).
- **Tests:** CI green on an empty-but-wired workspace; each image starts unconfigured, prints its lines, stays up, and runs as a non-root user.
- **Updates:** [README.md](../../../README.md) layout, `config/env.example` and the stack's `.env.example` (CI compares them).

### A1. The archive reader, index chains

- **Delivers:** `ssp-core::archive` for the index chain file: framing, schema 1 (header axis) and schema 2 (per-frame axis), `.pN` segments merged by timestamp, streaming zstd, a timestamp index, validation that refuses a frame whose 31 vectors disagree in length or whose axis is not strictly ascending ([tickvault-archive](../../market_data/reference/tickvault-archive.md)).
- **Fixtures:** written by **tickvault's own Python writer** (`backend/app/bin_codec/writer.py`) from a script in `tests/fixtures/`, so the fixture does not come from this reader's belief (rule 12); plus hand-broken copies for each refusal.
- **Evidence:** every index chain file in the archive decodes on `beonedge` (a throwaway container as uid 10001, read-only mount, `--network none`, as the survey did); per file, the frame count and first and last timestamps match tickvault's `scan.py`; the decode rate per day.

### A2. The registry and the calendar, for index chains

- **Delivers:** `ssp-core::registry` (the canonical keys of [security-id-plan](../../market_data/next/security-id-plan.md) §2, dense ids, the append-only file under `/app/data/registry/`) and `ssp-core::calendar` (days present per source, each file's expiry, DTE in trading days).
- **Tests:** the same archive always yields the same ids; a rebuild reproduces the saved registry; a new key gets the next id and no old id moves.

### A3. The clock, the view, Greeks

- **Delivers:** `clock` over one day and across days (straight from the archive; the store comes in B2), `view` (the chain at *t*, the spot from the chain file per SRC-6), `greeks` (ENG-7: Black-76 through `blackscholes`, the forward from put-call parity, IV by `calc_rational_iv`).
- **Tests:** look-ahead at the second, at the day's end and across days (rule 6); a gap second is a gap; Greeks against published Black-76 values to the precision `f32` allows; IV undefined where the plan says, never a number.

### A4. The simulator, minimal

- **Delivers:** `sim` with market intents, SIM-1's fill at the touch of *t + 1*, SIM-2's slippage line (both reference prices stored, row 23), SIM-3's percentage, positions, intraday square-off, P&L in paise (SIM-5); `costs` reading the admin tables with the seeded, unverified rows ([the reference](../reference/indian-market-costs-and-contracts.md)); `results` writing the Parquet files of [data-model](data-model.md) §3; `metrics` for Stage A's headline set (net P&L, trades, win rate, average win and loss, largest day profit and loss, max drawdown and its days).
- **Tests:** the charge arithmetic reproduces the reference's worked example to the paisa; fill timing; determinism (the same inputs give byte-identical Parquet).

### A5. The builder, minimal

- **Delivers:** `spec` and its interpreter for: the instrument, entry and exit times, DTE and weekday filters, legs chosen by `StrikeType` (ATM, ITM n, OTM n) and `ExactStrike`, leg stop-loss and target in points and percent ([strategy-spec](../../engine/next/strategy-spec.md)).
- **Tests:** the straddle example of the spec, evaluated over two fixture days, gives the fills written by hand in the test.

### A6. The service, minimal

- **Delivers:** `ssp-app` with migrations, the Access JWT check, the app login and sessions, the admin seeded from the `.env` and a page to create a user ([accounts-and-access](accounts-and-access.md)); strategies saved as versions; runs queued as jobs and run by the builder runner; progress over server-sent events; the results routes ([http-api](http-api.md)).
- **Tests:** every route refuses without both the Access JWT and the session, and refuses a mismatched email; a user never reads another's strategy or run; a job left by a crash is claimed again after its lease.

### A7. The dashboard, minimal

- **Delivers:** login; the builder form for A5's features; run setup; the jobs list; the results page (headline tiles with sample sizes, equity and underwater, daily P&L, the trade list filtered by DTE 0–6 and weekday) ([dashboard](dashboard.md)).
- **Tests:** Vitest for the forms; one Playwright journey: sign in, build the straddle, run it, read its trades.
- **Evidence (Stage A's gate):** the straddle over every archived NIFTY day, its wall time on `beonedge` and the numbers it reports, written to the platform's build log.

## 2. Stage B: widen every part

Each step widens one part to its plan in full. B1 to B3 widen the data; B4 to B7 the engine; B8 to B10 the product.

| Step | Widens | To the whole of | Evidence |
| --- | --- | --- | --- |
| B1 | the reader | the stock matrix (L5) and the index F&O matrix, header-axis segments | every archive file decodes; counts match tickvault's scan |
| B2 | the store | [replay-store-plan](../../market_data/next/replay-store-plan.md): transcoder, mmap reader, manifest, budget and eviction (CACHE-2, CACHE-3), nightly building outside 09:00–15:45 IST | the plan's §4 targets measured on `beonedge`, each with its command; the block length and codec chosen from measurements |
| B3 | the registry | stocks, stock and index futures, VIX, both index spots (SRC-6), Kite tokens as attributes | ids stable across a rebuild of the whole archive |
| B4 | the simulator | [simulator](../../engine/next/simulator.md) in full: limit and stop intents, the other fill models, positional and BTST holds, expiry settlement, derived bars (BAR-3), the replay session (ENG-5) | look-ahead tests at every boundary the plan lists |
| B5 | the builder | [strategy-spec](../../engine/next/strategy-spec.md) in full: every strike rule of SPEC-1 including the chain pick, overall risk, trailing, every re-entry, momentum, range breakout, the expression language and its indicators | each worked example of the spec reproduces its hand-written fills |
| B6 | Python | [python-strategies](../../engine/next/python-strategies.md): the `ssp` module, the SDK, the worker and its sandbox (PY-2) | the parity test: the straddle in Python gives the builder's fills exactly (ENG-2); the per-call overhead measured |
| B7 | analytics | [analytics-plan](../../engine/next/analytics-plan.md): the full Rust per-run set, sweeps and walk-forward with the trial registry (VAL-1), the Python analyses and their figures | each statistic checked against its reference implementation on a fixed series, within the stated tolerance |
| B8 | the dashboard | [dashboard](dashboard.md) in full: the chain panel and chain pick, the Python editor, the replay viewer at 1x–60x with at most three updates a second, sweep heatmaps, the analytics pages, compare, admin | Playwright journeys for each page |
| B9 | accounts | [accounts-and-access](accounts-and-access.md) in full: admin pages for users, storage, lot sizes and charges, jobs; the audit log; rate limits | the security tests of that plan |
| B10 | the feed | [feed-api-plan](../../market_data/next/feed-api-plan.md): `ssp-feed` and its manual in `docs/manual/` | every documented example request answers as documented |

## 3. Stage C: what waits on the operator

| Step | Waits on | Delivers |
| --- | --- | --- |
| C1 | row 18 (tickvault's candle layout) | the `candles` reader, OHLC mode and the hybrid mode (ENG-3, ENG-4) per [candles-plan](../../market_data/next/candles-plan.md) |
| C2 | row 19 | today's data in the feed, if the operator wants it |
| C3 | row 20 | return on margin, if the operator chooses it over the entered capital |
| C4 | rows 21, 22 | sharing; outside users' Python |
| C5 | the operator's request (rule 2) | `release_manager/` extended per [architecture §7](architecture.md); an export; the operator's deploy behind Access ([manual](../../manual/containers-and-deployment.md)) |

## 4. What may overlap

```
A0 ─► A1 ─► A2 ─► A3 ─► A4 ─► A5 ─┐
 └──────────► A6 (auth, db, jobs) ─┼─► A7 ─► Stage B
                                   │
B1 ─► B2 ─► B3  (data)             │   B4 ─► B5 ─► B6 ─► B7   (engine)
B8 starts beside B4 (pages against the API); B9 and B10 after B2 and B3.
```

A6 needs nothing from A1 to A5 until it runs a job, so it may be built beside them. In Stage B, the data steps and the engine steps touch different modules and may alternate.

## 5. Done, for the whole build

- Every milestone's tests pass and its evidence is in a build log with real numbers.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `ruff check`, `pytest`, the dashboard's typecheck, tests and build, and `./release_manager/status.sh --do validate` all pass (RULES.md "Verification").
- Coverage at or above 80% for Rust, Python and the dashboard, and the areas rule 12 names tested whatever the coverage says.
- Every document describes the code; every plan built is moved from `next/` to `completed/` with its commits.
- The open rows are still open, each switch named in the code's configuration and in its row.

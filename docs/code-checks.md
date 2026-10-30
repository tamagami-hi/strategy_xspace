# Code checks

**The code as last verified, and the one place its checks are recorded.** Each verification of changed code replaces this page whole; nothing is appended, so it always holds the current results only. Its history is in `git log -p docs/code-checks.md` and the build logs. While the code fingerprint below is unchanged, this page *is* the verification: docs work, planning, reviews and gates cite it and re-run nothing ([RULES.md](../RULES.md), "The code-check record").

## The fingerprint

| | |
| --- | --- |
| **Code fingerprint** | `e68b992` (2026-10-31 03:05 IST, the `product` track's `feat(results)`, the results routes), the last commit that changed code. A5's last code commit is the `engine` track's `bab6019`, A4's its `ea29696`, and A3's the `data` track's `648196d`. |
| **Verified by** | the `engine` worktree, 2026-10-31: the whole sweep and coverage at `c04ba80` (02:55 to 03:00 IST); then the Rust checks and coverage at `e68b992` (03:10 to 03:11 IST), with `track/engine` rebased onto it. `python/`, `ui/`, `release_manager/`, `config/`, `migrations/`, `docker/` and `.github/` are identical at the two commits. Not yet by CI: the pushed `main` is `63a9f2d`, whose code is `e2eb4ad`'s. |
| **Recorded** | 2026-10-31, by the `engine` track at A5's docs commit ([engine build log](engine/build-log.md) A5): the totals, the fingerprint, every table's rows at `e68b992`, and the `engine` track's modules. The other tracks' prose is kept from their last records. |
| **Stale when** | the command below prints anything other than `e68b992`. Then re-check only the code that changed (`git diff --stat e68b992..HEAD -- <the paths>`) and replace this page. |

```bash
git log -1 --format=%h -- crates python ui tests migrations docker config release_manager .github Cargo.toml Cargo.lock rust-toolchain.toml .dockerignore ':(exclude)*.md'
```

## The checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --locked -- -D warnings` | pass, no warnings |
| `cargo audit` (dependency advisories) | pass. One allowed warning: RUSTSEC-2024-0436, `paste` 1.0.15 unmaintained, through `simba`, `nalgebra`, `statrs` and `blackscholes` in `ssp-core`, the `data` track's (`ed3eada`). 357 crates, 1,395 advisories. RUSTSEC-2026-0383 is gone since the `product` track's `a4dca4e` (`webpki-root-certs` 1.0.11). |
| `cargo test --locked` | **715 passed**, 0 failed, 0 ignored |
| Rust coverage (`cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80`) | **lines 97.24%** (14,577, 402 missed); regions 94.08% (24,070, 1,426 missed); functions 96.69% (1,961, 65 missed) |
| Python: `uv run --locked ruff check` | all checks passed |
| Python: `pytest` with coverage (at least 80%) | 7 passed; **85.29%** (34 statements, 5 missed) |
| Dashboard: `npm run typecheck` | pass |
| Dashboard: `npm audit --omit=dev --audit-level=high` | 0 vulnerabilities |
| Dashboard: Vitest with coverage (`npm run coverage`, at least 80%) | 19 passed in 7 files; statements 100% (138), branches 89.61% (69 of 77), functions 100% (67), **lines 100%** (119) |
| Dashboard: `npm run build` | JS 341.28 kB (107.81 kB gzip), CSS 2.36 kB, `index.html` 0.39 kB |
| End to end (Playwright, against `ssp-app`) | not run at this fingerprint; `ssp-app` and `ui/` changed since CI last ran it |
| Release scripts: `bash -n`, ShellCheck at error severity, the path contract, the two env examples' keys | `bash -n` passes on 17 files, `./release_manager/status.sh --do validate` passes, and the two env examples hold the same 34 keys; ShellCheck was not run (not installed locally), and the scripts are unchanged since CI passed it at `e2eb4ad` |
| Images `app`, `feed`, `worker` | not built at this fingerprint |

## The test suites

| Suite | Where | Tests |
| --- | --- | --- |
| `ssp-core` unit | `tests/unit/core/`, included in `ssp_core`'s library | 476 |
| `ssp-app` unit | `tests/unit/app/` | 91 |
| `ssp-app` integration (needs Postgres) | `tests/integration/app/` | 139 |
| `ssp-feed` unit | `tests/unit/feed/` | 6 |
| `ssp-feed` integration | `tests/integration/feed/` | 3 |
| Python worker | `tests/python/ssp_worker/` | 7 |
| Dashboard (Vitest) | `ui/tests/` | 19, in 7 files |
| End to end (Playwright) | `ui/tests/e2e/smoke.spec.ts` | 1, not run at this fingerprint |

## The modules

Lines are the file's length; "covered" is llvm-cov's line coverage from the run above; tests are the `#[test]` and `#[tokio::test]` functions in the file's mirror under `tests/`.

Not in the tables:
- `ssp-core/src/lib.rs`, each `mod.rs`, and `ssp-app`'s `admin.rs`, `auth.rs` and `jobs.rs` only declare modules (and include the tests by `#[path]`), so llvm-cov reports no lines for them.
- `ssp-app/build.rs` reruns the build when `migrations/` changes.
- The test helpers hold no tests of their own: the `support.rs` of `tests/unit/core/` `access`, `adjust`, `archive`, `backtest`, `costs`, `metrics`, `registry`, `results`, `sim` and `spec`; `registry/handmade.rs`; `greeks_priced.rs`; and `tests/integration/support/`.

### `ssp-core::archive`: reading tickvault's index chain files (A1; `chain::axes` in A2; `DayColumns` in A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `archive/framing.rs` | 108 | 100% | `framing.rs` 8 |
| `archive/wire.rs` | 137 | 100% | `wire.rs` 8 |
| `archive/layout.rs` | 229 | 100% | `layout.rs` 11 |
| `archive/source.rs` | 22 | 100% | `source.rs` 4 |
| `archive/order.rs` | 38 | 100% | `order.rs` 6 |
| `archive/check.rs` | 285 | 100% | `check.rs` 9 |
| `archive/error.rs` | 91 | 93.33% | none of its own |
| `archive/chain/header.rs` | 119 | 100% | `chain/header.rs` 6 |
| `archive/chain/frame.rs` | 185 | 100% | `chain/frame.rs` 11 |
| `archive/chain/columns.rs` | 137 | 100% | `chain/columns.rs` 2 |
| `archive/chain/scan.rs` | 341 | 99.21% | `chain/scan.rs` 13 |
| `archive/chain/day.rs` | 226 | 100% | `chain/day.rs` 9 |
| `archive/chain/axes.rs` | 112 | 100% | `chain/axes.rs` 5 |
| `archive/chain/plan.rs` | 264 | 96.12% | `chain/plan.rs` 2 |

- **Does:** framing and streaming zstd; schemas 1 and 2; `.pN` segments merged by the one timestamp rule; malformed frames refused; schema-1 days `axis_untrusted`; a streaming axis reader that never holds a day; the underlying as its folder's name, ordered by its bytes. **`DayColumns`** holds a day as the columns a run reads, 4 bytes a cell, a value that does not fit kept whole beside its column. It is built in two streaming reads, and its size, [simulator](engine/next/simulator.md) §2's formula, is known before any cell exists.
- **Evidence:** all 386 files on `beonedge` decoded and matched tickvault's `scan_frames` ([a1-decode](market_data/reports/2026-10-30/a1-decode.md)).
- **Weakest files:** `chain/plan.rs`: a second read meeting another frame where the plan has one (line 172), and one of its 14 functions; `error.rs`: 2 of its 30 lines.
- **Open:** `DayColumns::holds`, `duplicates`, `refused_frames` and `axis_untrusted` are read only by tests until the run's day records (A4, A5). The replay store fills `DayColumns` from B2.

### `ssp-core::registry`: security ids for index chains (A2; the classifier's keys and `market` in A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `registry/key.rs` | 332 | 100% | `key.rs` 10 |
| `registry/bytes.rs` | 132 | 100% | `bytes.rs` 7 |
| `registry/record.rs` | 253 | 100% | `record.rs` 13 |
| `registry/log.rs` | 126 | 100% | `log.rs` 9 |
| `registry/table.rs` | 131 | 100% | `table.rs` 9 |
| `registry/writer.rs` | 163 | 91.80% (regions 78.65%, functions 66.67%) | `writer.rs` 10 |
| `registry/register.rs` | 211 | 97.28% | `register.rs` 11 |
| `registry/rebuild.rs` | 174 | 97.69% | `rebuild.rs` 8 |
| `registry/summary.rs` | 67 | 97.30% | `summary.rs` 3 |
| `registry/market.rs` | 254 | 97.19% (functions 78.95%) | `market.rs` 7 |
| `registry/error.rs` | 87 | 61.54% | none of its own |
| golden files | `tests/fixtures/registry/registry.v1.log`, `registry.v1.sensex.log` | | `golden.rs` 4, `golden_sensex.rs` 5 |

- **Does:** keys spelled from the exchange classifier (security-id-plan §2), dense ids from 1, `registry.v1.log` with CRC-32C records, the lock, torn tails truncated and bad records refused (a key whose exchange is not its underlying's classified one among them), registration in archive order with an unclassified index listed and given no key, the rebuild check, and each registered day's row of the market table (`market/daily/<UNDERLYING>.parquet`).
- **Over the fixtures:** 245 ids on 5 source-days and a 28,516-byte log that the rebuild reproduces; with `tests/fixtures/sensex/` too, 260 ids on 6 source-days in 30,352 bytes, the second golden file.
- **Evidence:** all 390 index chain days on `beonedge` registered, 10,863 ids in a 1,581,892-byte log, which the rebuild reproduced ([a2-register](market_data/reports/2026-10-30/a2-register.md)).
- **Weakest files:**
  - `writer.rs`: 8 of its 18 functions and 49 of its 192 regions are never run.
  - `error.rs`: 10 of its 26 lines are never run.
  - `market.rs`: the row of an unclassified index's day (line 138), and 4 of its 19 functions.
- **Open:** nothing in `src` calls `write_market_days`: A6's `registry_check` job (`f11a2f7`) registers without it. That job reads `Registration.indices_found` and `Opened.created`, which only tests read before.

### `ssp-core::calendar`: days, expiries, DTE and market hours (A2)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `calendar/days.rs` | 85 | 100% | `days.rs` 12 |
| `calendar/market.rs` | 68 | 100% | `market.rs` 12 |

- **Open:** `IndexDay::error` is read only by tests until A6's listing. A6's hold and its jobs route (`f11a2f7`) read `MarketHours.date`, `MarketHours.trading_day` and `MarketState::Open`'s `closes`, and `greeks` reads `SessionRow.expiring_index_close`.

### `ssp-core::exchange` and `ssp-core::tables`: the classifier and the admin rows (A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `exchange.rs` | 63 | 100% | `exchange.rs` 4 |
| `tables.rs` | 304 | 100% | `tables.rs` 7 |

- **Does:** the one exchange classifier (BANKEX and SENSEX on BSE; the other indices and India VIX on NSE; every stock NSE's; an index with no row none), and the six admin tables' rows as data, each with the lookup of the row in force.
- **Open:** A6's loader of the session and holiday rows (`f11a2f7`) reads `Exchange::from_name` and `Segment::from_name`; the other `tables` enums' `from_name`, and the `tables` enums' `ALL`, are read only by tests until A6 loads the other tables. `SessionRow.id` and `.verified` have no reader planned yet.

### `ssp-core::clock`, `view` and `greeks`: a run's days, what a strategy sees, IV and Greeks (A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `clock.rs` | 112 | 100% | `clock.rs` 6 |
| `view.rs` | 158 | 100% | `view.rs` 9 |
| `greeks.rs` | 214 | 100% | `greeks.rs` 8, against `tests/fixtures/greeks/black76.json` |

- **Does:** a run's days in order, the next one prefetched, at most two open, a day over its budget refused before it is built; one day's frames captured at or before *t*, with their age, ATM and ids; Black-76 IV and Greeks through `blackscholes` 0.24.0, each unknown with its reason. Over 144 reference cases, the worst error is 127 `f32` epsilons of each quantity's scale (200 allowed).
- **Open:** `Clock` is read only by tests until the run's entry point and the replays read it. `View::now`, `captured`, `spot_id` and `vix_id`, `Snapshot::age`, `vix` and `security_id`, `Greeks`' `delta` to `rho`, `FramePricing.risk_free_rate_id` and `greeks::Values.price` are read only by tests (market data build log, A3). Greeks are not cached yet.

### `ssp-core::catalogue`: what can be backtested (A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `catalogue/build.rs` | 258 | 99.55% | `catalogue/build.rs` 5 |
| `catalogue/object.rs` | 71 | 100% | none of its own |

- **Does:** http-api §8's object for the index chains and India VIX, with its seven reasons, from the archive's listing, the registry, the classifier and the admin rows.
- **Open:** `build_catalogue` is read only by tests until A6's `GET /api/v1/market/underlyings` and B10's `GET /api/feed/v1/underlyings`. Line 183, the charges check with no date to make it on, is not run.

### `ssp-core::access`: the Access JWT check (A6, the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `access/keys.rs` | 87 | 100% | `keys.rs` 8 |
| `access/token.rs` | 140 | 88.73% | `token.rs` 17 |

Its prose is the `product` track's, written at A6's docs commit.

### `ssp-core::results`: a run's and a view's files (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `results/table.rs` | 255 | 100% | `table.rs` 7 |
| `results/fills.rs` | 323 | 100% | `fills.rs` 5 |
| `results/trades.rs` | 251 | 96.70% | `trades.rs` 3 |
| `results/daily.rs` | 269 | 96.72% | `daily.rs` 3 |
| `results/equity.rs` | 104 | 100% | `equity.rs` 4 |
| `results/events.rs` | 68 | 100% | `events.rs` 1 |
| `results/settings.rs` | 161 | 100% | `settings.rs` 4 |
| `results/view.rs` | 127 | 100% | `view.rs` 3 |
| `results/json.rs` | 35 | 94.74% | `json.rs` 3 |
| `results/folder.rs` | 44 | 100% | `folder.rs` 3 |

- **Does:** the run's files of [data-model](plans/next/data-model.md) §3 and a view's of [analytics-worker](engine/next/analytics-worker.md) §3, in Parquet (ZSTD) and JSON. Each carries `ssp_schema` 1 and is refused without it, with another version or with other columns. Unknown values are null, never 0; nano-paise are `decimal(38,0)`; the same rows give byte-identical files. A run is written under `.<name>.partial` and renamed when complete, never over a finished folder or into a leftover partial one. The equity curve keeps each minute's last second, every fill second and each day's first and last.
- **Weakest files:** `trades.rs` (5 of its 20 functions never run), `daily.rs` (4 of 22) and `json.rs` (7 of its 43 regions).
- **Open:**
  - `PartialFolder` is read only by tests until A6's builder runner makes a run's folder; `backtest::run` writes into the one it is given.
  - The pyarrow round trip of these files is B6's (the `product` track's).

### `ssp-core::metrics`: the thin slice's metrics (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `metrics/value.rs` | 89 | 100% | `value.rs` 3 |
| `metrics/days.rs` | 69 | 100% | `days.rs` 4 |
| `metrics/trades.rs` | 41 | 100% | `trades.rs` 3 |
| `metrics/drawdown.rs` | 102 | 100% | `drawdown.rs` 5 |
| `metrics/report.rs` | 93 | 100% | `report.rs` 4 |

- **Does:** the 17 keys of [analytics-plan](engine/next/analytics-plan.md) §2's thin slice from a view's days and trades, in paise, each with its sample size and unknown when a day or trade it rests on is unknown; the deepest drawdown episode, `censored` when not recovered; the result's four labels.
- **Open:** the rest of the metric table is B7's.

### `ssp-core::spec`: the strategy document and its interpreter (A5; its parsing built in the `engine` track's A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `spec/json.rs` | 284 | 93.43% | `json.rs` 6 |
| `spec/decimal.rs` | 66 | 100% | `decimal.rs` 4 |
| `spec/issue.rs` | 104 | 100% | `issue.rs` 2 |
| `spec/document.rs` | 332 | 100% | `document.rs` 1 |
| `spec/values.rs` | 157 | 98.73% | `values.rs` 3 |
| `spec/read.rs` | 308 | 93.15% | `read.rs` 5 |
| `spec/read_document.rs` | 315 | 96.35% | `read_document.rs` 8 |
| `spec/read_legs.rs` | 307 | 95.75% | `read_legs.rs` 4 |
| `spec/read_filters.rs` | 173 | 94.70% | `read_filters.rs` 4 |
| `spec/read_params.rs` | 102 | 91.76% | none of its own |
| `spec/params.rs` | 129 | 98.13% | `params.rs` 4 |
| `spec/resolve.rs` | 123 | 98.89% | `resolve.rs` 2 |
| `spec/validate.rs` | 206 | 99.42% | `validate.rs` 10 |
| `spec/series.rs` | 170 | 100% | `series.rs` 4 |
| `spec/schema.rs` | 120 | 98.86% | `schema.rs` 3 |
| `spec/underlying.rs` | 76 | 100% | `underlying.rs` 3 |
| `spec/strike.rs` | 82 | 90.91% | `strike.rs` 3 |
| `spec/levels.rs` | 81 | 100% | `levels.rs` 5 |
| `spec/strategy.rs` | 193 | 99.12% | through `backtest`'s tests |
| `spec/entries.rs` | 237 | 94.06% | through `backtest`'s tests |
| `spec/risk.rs` | 114 | 88.51% | through `backtest`'s tests |

- **Does:** reads the document from its text, keeping each number's decimal text; refuses unknown fields; resolves parameters; reports [strategy-spec](engine/next/strategy-spec.md) §9's codes, `E_UNDERLYING` and `W_NOT_BACKTESTABLE` against a catalogue among them (`underlying`); gives the JSON Schema of `GET /strategies/schema` and the series and columns a document reads. **The interpreter** (`strategy`, `entries`, `risk`, `strike`, `levels`) runs spec §1's steps 3 to 7 for example A's features and a leg's simple momentum, at each captured second `backtest` steps it on. Only those features are typed; every other documented key is accepted only when null or empty.
- **Weakest files:** `risk.rs` (88.51%: a refused exit order and the overall stop's unset cases), `strike.rs` (90.91%: the names of four unresolved reasons) and `read_params.rs` (91.76% of lines, 85.35% of regions).
- **Open:** the strategy save and validate routes do not yet call `check_underlying` (A6's). Everything else of the builder is B4's and B5's.

### `ssp-core::costs`: charges, brokerage and lot sizes (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `costs/units.rs` | 11 | 100% | `units.rs` 1 |
| `costs/charges.rs` | 193 | 99.22% | `charges.rs` 8 |
| `costs/brokerage.rs` | 60 | 96.97% | `brokerage.rs` 2 |
| `costs/day.rs` | 58 | 100% | `day.rs` 3 |
| `costs/lots.rs` | 26 | 100% | `lots.rs` 2 |

- **Does:** each charge component exact from the `tables` rows of the underlying's exchange, in 10^-18 paise (GST in 10^-27); a fill's parts rounded up to the nano-paisa and a day's charges up to the paisa per exchange segment; brokerage plans, the plan's row kept apart from the charge rows (A5); lot sizes by the contract's expiry.
- **Evidence:** [the costs reference](plans/reference/indian-market-costs-and-contracts.md) §9 by hand: example A ₹62.0251 unrounded and ₹62.03 for the day, example B ₹966.2155 and ₹966.22; a SENSEX sale charged from BSE's rows with no IPFT, a NIFTY one from NSE's.
- **Open:** settlement and the exercise STT are B4's.

### `ssp-core::sim`: fills, positions and P&L (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `sim/quote.rs` | 71 | 100% | `quote.rs` 2 |
| `sim/order.rs` | 92 | 90.62% | `order.rs` 2 |
| `sim/record.rs` | 156 | 100% | `record.rs` 2 |
| `sim/book.rs` | 366 | 99.36% | `book.rs` 12 |
| `sim/day.rs` | 58 | 100% | none of its own |

- **Does:** market orders on index options, filled at the touch of the next captured second after the decision and never at it; slippage against the decision second's LTP, its bid and ask kept; one pending order per leg; positions, square-off, the excursions marked each second, the close's rules and P&L in paise. Prices come through `view` behind a `Quotes` trait.
- **Weakest file:** `order.rs` (90.62% of lines, 88.00% of regions).
- **Open:** limit and stop orders and the other fill models are B4's.

### `ssp-core::adjust`: a view of a finished run (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `adjust/filters.rs` | 98 | 100% | `filters.rs` 4 |
| `adjust/slippage.rs` | 72 | 100% | `slippage.rs` 4 |
| `adjust/view.rs` | 273 | 99.12% | `view.rs` 5 |

- **Does:** applies a view's filters (excluded dates, DTE, weekdays, VIX, regimes) and its slippage percentage (every fill, entries only or exits only) to a run's stored fills, trades and days, recomputing each kept fill's charges at its booked price; the base view comes from the document's own filters and percentage. A day's filters are judged from its `DayKeys`, the rule the interpreter's in-run filters use too (A5).
- **Evidence:** a day read at 0% and at 5% keeps its fills, exits and stop levels, and at 5% its percentage is 74,263 paise; every kept day and trade satisfies the decomposition identity; over seven fixture days and three filter sets, the filters after the run give the same day statuses, kept fills and metrics as inside it (A5's class test).
- **Open:** the adjustment routes are A6's.

### `ssp-core::backtest`: the run's one entry point (A5)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `backtest/input.rs` | 164 | 41.18% | none of its own |
| `backtest/run.rs` | 175 | 95.86% | `run.rs` 8 |
| `backtest/session.rs` | 127 | 79.12% | none of its own |
| `backtest/days.rs` | 344 | 94.64% | none of its own |
| `backtest/vix.rs` | 67 | 100% | none of its own |
| `backtest/write.rs` | 36 | 100% | none of its own |
| `backtest/record.rs` | 35 | no lines of its own | |
| module tests | | | `example_a.rs` 4, `entry.rs` 4, `filters.rs` 3, `legs.rs` 3, `resolution.rs` 3 |

- **Entry point:** `ssp_core::backtest::run(input, progress, stop)` ([simulator](engine/next/simulator.md) §1 and its "As built"): the document checked against the run and the catalogue built for its range, the range's trading dates walked with `clock`, `view`, the interpreter, `sim` and `costs`, and the run's files, `run.json` and the base view written with `results`, `adjust` and `metrics`. It reads `Clock`, `View`, `IndexDay::error`, `lots::lot_size`, `Sim` and `DayTotals`, which earlier records listed as read only by tests.
- **Over its fixtures:** example A's ten fills over `tests/fixtures/examples/` (seven NIFTY days written through tickvault's `IndexBinWriter` at `5f62a2f`), each to the paisa as worked out by hand; under the base view's 0.5% its two days net −₹10,644.47. One document over NIFTY, BANKNIFTY and SENSEX is charged ₹7,567.34, ₹7,781.52 and ₹7,542.12 (NSE, NSE, BSE), with SENSEX's ATM call and put ids 253 and 254.
- **Weakest files:** `input.rs` (its errors' messages and `FillModel::from_name`, which the `product` track's run rows will read) and `session.rs` (a stock or unclassified underlying, and a day with no session in force, which the catalogue refuses first).
- **Open:** the `product` track's builder runner (A6) and `ssp-app check run` (A7) do not yet call it; the events cap `SSP_MAX_EVENTS_PER_RUN` has no reader.

### `ssp-app`: the service and its headless runners (A0 to A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `main.rs` | 70 | 98.21% | integration `binary.rs` 5 |
| `lib.rs` | 194 | 93.02% | |
| `config.rs` | 196 | 100% | unit `config.rs` 19 |
| `http.rs` | 168 | 99.00% | unit `http.rs` 10, integration `server.rs` 3 |
| `db.rs` | 39 | 100% | integration `migrations.rs` 7, `schema.rs` 1, `seeds.rs` 4 |
| `cli.rs` | 187 | 100% | unit `cli.rs` 12 |
| `check.rs` | 66 | 82.50% | integration `check.rs` 8 |
| `register.rs` | 348 | 93.81% | unit `register.rs` 3, integration `register.rs` 9 |

- **Entry points:** serving on 47450 with `GET /health`; `ssp-app check decode` and `ssp-app check register`, with the flags `--archive`, `--registry`, `--underlying` (any index folder's name, capital letters and digits, 1 to 31 bytes), `--from` and `--to`.
- **Weakest files (the `check` runners):** `check.rs`: a decode error other than a missing folder, a report that cannot be written, an unmeasured rate, and one argument of the summary line; `register.rs`: a failed registration, log read or report write, and two arguments of the summary line. The summary lines' arguments are marked unrun although tests check those lines.
- **The schema:** `migrations/0001_init.sql` (every table) and `0002_seed_costs.sql` (sessions, index lots and charges, all unverified). They are migrated at start and tested by the integration tests above.

### `ssp-app`: the A6 files so far (the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `admin/console.rs` | 199 | 93.38% | |
| `admin/percent.rs` | 55 | 100% | unit `admin/percent.rs` 4 |
| `admin/plans.rs` | 202 | 94.01% | |
| `admin/rates.rs` | 308 | 98.82% | |
| `admin/users.rs` | 120 | 98.73% | |
| `auth/cookie.rs` | 31 | 100% | unit `auth/cookie.rs` 3 |
| `auth/gate.rs` | 111 | 95.00% | |
| `auth/login.rs` | 268 | 100% | unit `auth/login.rs` 3 |
| `auth/password.rs` | 86 | 98.11% | unit `auth/password.rs` 8 |
| `auth/rules.rs` | 28 | 100% | unit `auth/rules.rs` 2 |
| `auth/seed.rs` | 80 | 98.44% | |
| `auth/session.rs` | 156 | 98.99% | |
| `auth/token.rs` | 23 | 100% | |
| `catalogue.rs` | 130 | 98.84% | |
| `clock.rs` | 14 | 100% | |
| `db/admin_rows.rs` | 273 | 95.59% | |
| `db/attempts.rs` | 66 | 100% | |
| `db/audit.rs` | 39 | 100% | |
| `db/caller.rs` | 142 | 100% | |
| `db/feed_role.rs` | 193 | 100% | unit `db/feed_role.rs` 3 |
| `db/page.rs` | 118 | 100% | unit `db/page.rs` 4 |
| `db/runs.rs` | 242 | 98.19% | |
| `db/sessions.rs` | 95 | 100% | |
| `db/settings.rs` | 26 | 100% | |
| `db/shares.rs` | 160 | 97.35% | |
| `db/strategies.rs` | 259 | 97.38% | |
| `db/tables.rs` | 211 | 94.63% | |
| `db/users.rs` | 179 | 100% | |
| `http/error.rs` | 188 | 97.03% | unit `http/error.rs` 5 |
| `http/extract.rs` | 55 | 96.30% | |
| `http/filters.rs` | 315 | 97.92% | unit `http/filters.rs` 4 |
| `http/jobs.rs` | 142 | 95.96% | |
| `http/market.rs` | 53 | 100% | |
| `http/results.rs` | 345 | 97.71% | |
| `http/rows.rs` | 151 | 99.26% | |
| `http/runs.rs` | 356 | 98.28% | |
| `http/shares.rs` | 104 | 98.48% | |
| `http/strategies.rs` | 296 | 97.05% | |
| `jobs/hold.rs` | 64 | 100% | unit `jobs/hold.rs` 6 |
| `jobs/market.rs` | 114 | 97.14% | unit `jobs/market.rs` 3 |
| `jobs/queue.rs` | 358 | 98.52% | unit `jobs/queue.rs` 2 |
| `jobs/registry.rs` | 123 | 80.85% (regions 76.10%, functions 72.73%) | |
| `jobs/runner.rs` | 246 | 85.16% | |

The other integration tests (`tests/integration/app/`, 67): `access.rs` 5, `admin_users.rs` 5, `console.rs` 5, `feed_role.rs` 3, `hold.rs` 7, `isolation.rs` 5, `jobs.rs` 6, `login.rs` 6, `queue.rs` 11, `secrets.rs` 1, `seed.rs` 4, `sessions.rs` 9. Their prose is the `product` track's, written at A6's docs commit.

### `ssp-feed`: the market data API (A0 skeleton)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `main.rs` | 28 | 96.30% | integration `binary.rs` 2 |
| `lib.rs` | 28 | 89.47% | |
| `config.rs` | 43 | 100% | unit `config.rs` 4 |
| `http.rs` | 28 | 100% | unit `http.rs` 2, integration `server.rs` 1 |

- **Entry point:** serving on 47451 with `GET /health`. Nothing else is built (B10).

### `python/ssp_worker`: the analytics worker (A0 scaffold)

- `__main__.py`, 50 lines (34 statements), 85% covered; lines 31, 42–44 and 50 are not run. 7 tests.
- `__init__.py` is empty.
- Waits for jobs; no analysis is built (B6).

### `ui/`: the dashboard (A0 scaffold)

- `src/`: `main.tsx`, `router.tsx`, `api/client.ts`, `api/types.ts`, `api/queries/health.ts`, `pages/shell/AppShell.tsx` and `pages/home/HomePage.tsx`, 147 lines in all, 100% of lines covered.
- `src/styles/`: `tokens.css`, `shell.module.css` and `home.module.css`, 91 lines.
- Tests: `api/client`, `pages/home/HomePage` and `router` (7 tests), and the end-to-end smoke test (1).
- Nothing beyond the shell is built (A7).

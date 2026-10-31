# Code checks

**The code as last verified, and the one place its checks are recorded.** Each verification of changed code replaces this page whole; nothing is appended, so it always holds the current results only. Its history is in `git log -p docs/code-checks.md` and the build logs. While the code fingerprint below is unchanged, this page *is* the verification: docs work, planning, reviews and gates cite it and re-run nothing ([RULES.md](../RULES.md), "The code-check record").

## The fingerprint

| | |
| --- | --- |
| **Code fingerprint** | `f090b54` (2026-10-31 14:58 IST, `test(worker)`: let the audited child read the interpreter's urandom, made alone on `main` at Stage A's gate), the last commit that changed code; it changes only `tests/python/ssp_worker/test_child_audit.py`. Before it, `19a7c3b` (12:45 IST, the `product` track's `fix(runs)`: keep a run's lot-size rows and name the unverified ones). A7's build is the `product` track's `0f305ba` to `5eec747`, after its design in architecture §2 (`21e4b73`), made in a second worktree while B6 was reviewed, with its review's fixes `74169e9`, `28fbb5c` and `19a7c3b`. B6's code is the `product` track's `fbcafb9` to `526140e`. B3's is the `data` track's `6b6b4a4` to `3037548`, with its review's fix `f2380c7`; B1's is its `6752fe4` to `dd43951`, and A3's its `648196d`. A6's is the `product` track's `12310c2` to `a965216`, with its review's fixes `37cddcb` to `d82f056`. A5's last code commit is the `engine` track's `d44edd7`, and A4's its `ea29696`. |
| **Verified by** | the `product` track's whole sweep at `19a7c3b`, 2026-10-31, 12:47 to 12:50 IST: RULES.md's sweep, Rust, Python and dashboard coverage, `cargo audit`, `npm audit` and the Playwright journey. The end-to-end run's first attempt found 127.0.0.1:47450 taken and stopped, as its configuration means it to; run again once with the port free, it passed. Every other step passed on its first run. CI run [41187840222](https://github.com/tamagami-hi/strategy_xspace/actions/runs/41187840222) on the pushed `d51fb60` (code `19a7c3b`): every job green but the Python worker, whose one failure `f090b54` corrects ([the engine's build log](engine/build-log.md) B6a). At `f090b54`, from `python/`: `uv run --locked ruff check` passes, and `pytest ../tests/python` with coverage gives 94 passed, 90.86%, as before; nothing else changed, so nothing else was re-run. |
| **Recorded** | 2026-10-31, after `f090b54`: the header and the Python rows. The rest is the `product` track's record at A7's second docs commit, after its review's fixes ([the platform's build log](plans/build-log.md) A7): the header, every table from that sweep (every file's lines and coverage are the last record's but `ssp-app`'s `jobs/builder.rs` and `jobs/charged.rs`, and the dashboard's shell, builder and results), and the prose of `ssp-app`'s A6 section and the dashboard. The other tracks' prose is kept from their last records. |
| **Stale when** | the command below prints anything other than `f090b54`. Then re-check only the code that changed (`git diff --stat f090b54..HEAD -- <the paths>`) and replace this page. |

```bash
git log -1 --format=%h -- crates python ui tests migrations docker config release_manager .github Cargo.toml Cargo.lock rust-toolchain.toml .dockerignore ':(exclude)*.md'
```

## The checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --locked -- -D warnings` | pass, no warnings |
| `cargo audit` (dependency advisories) | pass. One allowed warning: RUSTSEC-2024-0436, `paste` 1.0.15 unmaintained, through `simba`, `nalgebra`, `statrs` and `blackscholes` in `ssp-core`, the `data` track's (`ed3eada`). 357 crates, 1,395 advisories. |
| `cargo test --locked` | **808 passed**, 0 failed, 0 ignored |
| Rust coverage (`cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80`) | **lines 96.95%** (17,367, 530 missed); regions 93.56% (28,523, 1,836 missed); functions 95.45% (2,310, 105 missed) |
| Python: `uv run --locked ruff check` | all checks passed |
| Python: `pytest` with coverage (at least 80%) | 94 passed; **90.86%** (722 statements, 66 missed) |
| Dashboard: `npm run typecheck` | pass |
| Dashboard: `npm audit --omit=dev --audit-level=high` | 0 vulnerabilities |
| Dashboard: Vitest with coverage (`npm run coverage`, at least 80%) | 76 passed in 21 files; statements 99.06% (741 of 748), branches 89.43% (525 of 587), functions 98.84% (343 of 347), **lines 98.98%** (683 of 690) |
| Dashboard: `npm run build` | JS 384.87 kB (119.78 kB gzip), CSS 6.24 kB, `index.html` 0.39 kB |
| End to end (Playwright, against `ssp-app`) | **2 passed** (4.5 s): the smoke test and A7's journey, against `ssp-app` built at `19a7c3b` on 127.0.0.1:47450, over `tests/fixtures/examples` and a database and data folder the run makes and drops (`ui/tests/e2e/serve.sh`) |
| Release scripts: `bash -n`, ShellCheck at error severity, the path contract, the two env examples' keys | `bash -n` passes on 17 files, `./release_manager/status.sh --do validate` passes, and the two env examples hold the same 33 keys; ShellCheck was not run (not installed locally), and the scripts are unchanged since CI passed it at `e2eb4ad` |
| Images `app`, `feed`, `worker` | none built at this fingerprint; `app` was built at `efa76ea` for A7's evidence, Stage A's gate (`ssp-app:a7-efa76ea`, 117 MB, removed after it) |

## The test suites

| Suite | Where | Tests |
| --- | --- | --- |
| `ssp-core` unit | `tests/unit/core/`, included in `ssp_core`'s library | 530 |
| `ssp-app` unit | `tests/unit/app/` | 100 |
| `ssp-app` integration (needs Postgres) | `tests/integration/app/` | 169 |
| `ssp-feed` unit | `tests/unit/feed/` | 6 |
| `ssp-feed` integration | `tests/integration/feed/` | 3 |
| Python worker (needs Postgres) | `tests/python/ssp_worker/` | 94 |
| Dashboard (Vitest) | `ui/tests/` | 76, in 21 files |
| End to end (Playwright) | `ui/tests/e2e/`: `smoke.spec.ts` 1, `journey.spec.ts` 1 | 2 |

## The modules

Lines are the file's length; "covered" is llvm-cov's line coverage from the run above; tests are the `#[test]` and `#[tokio::test]` functions in the file's mirror under `tests/`.

Not in the tables:
- `ssp-core/src/lib.rs`, each `mod.rs`, and `ssp-app`'s `admin.rs`, `auth.rs` and `jobs.rs` only declare modules (and include the tests by `#[path]`), so llvm-cov reports no lines for them.
- `ssp-app/build.rs` reruns the build when `migrations/` changes.
- The test helpers hold no tests of their own: the `support.rs` of `tests/unit/core/` `access`, `adjust`, `archive`, `archive/matrix`, `backtest`, `costs`, `metrics`, `registry`, `results`, `sim` and `spec`; `registry/handmade.rs`; `greeks_priced.rs`; and `tests/integration/support/`.

### `ssp-core::archive`: reading tickvault's files (A1; `chain::axes` in A2; `DayColumns` in A3; the matrices in B1; their headers' rows in full in B3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `archive/framing.rs` | 108 | 100% | `framing.rs` 8 |
| `archive/wire.rs` | 145 | 100% | `wire.rs` 9 |
| `archive/layout.rs` | 299 | 100% | `layout.rs` 12 |
| `archive/source.rs` | 22 | 100% | `source.rs` 4 |
| `archive/order.rs` | 38 | 100% | `order.rs` 6 |
| `archive/check.rs` | 319 | 100% | `check.rs` 9 |
| `archive/error.rs` | 93 | 96.77% | none of its own |
| `archive/chain/header.rs` | 119 | 100% | `chain/header.rs` 6 |
| `archive/chain/frame.rs` | 177 | 100% | `chain/frame.rs` 11 |
| `archive/chain/columns.rs` | 137 | 100% | `chain/columns.rs` 2 |
| `archive/chain/scan.rs` | 204 | 99.32% | `chain/scan.rs` 13 |
| `archive/chain/day.rs` | 226 | 100% | `chain/day.rs` 9 |
| `archive/chain/axes.rs` | 113 | 100% | `chain/axes.rs` 5 |
| `archive/chain/plan.rs` | 264 | 96.12% | `chain/plan.rs` 2 |
| `archive/segment.rs` | 222 | 99.31% | through `chain/scan.rs` and `matrix/scan.rs` |
| `archive/matrix/header.rs` | 112 | 100% | `matrix/header.rs` 7 |
| `archive/matrix/frame.rs` | 219 | 100% | `matrix/frame.rs` 9 |
| `archive/matrix/columns.rs` | 127 | 100% | `matrix/columns.rs` 3 |
| `archive/matrix/scan.rs` | 124 | 100% | `matrix/scan.rs` 6 |
| `archive/matrix/report.rs` | 99 | 100% | `matrix/report.rs` 4 |

- **Does:** framing and streaming zstd; schemas 1 and 2; `.pN` segments merged by the one timestamp rule; malformed frames refused; schema-1 days `axis_untrusted`; a streaming axis reader that never holds a day; the underlying as its folder's name, ordered by its bytes. **`DayColumns`** holds a day as the columns a run reads, 4 bytes a cell, a value that does not fit kept whole beside its column. It is built in two streaming reads, and its size, [simulator](engine/next/simulator.md) §2's formula, is known before any cell exists.
- **The matrices** (B1): the STOCKS and INDICES_FnO headers and frames (four legs, each eleven columns and five depth levels of six), refused at their first fault (`depth_levels` among them), a future slot beyond its row's futures read as unknown, and a day's `.pN` segments merged by the one timestamp rule, each frame against its own segment's header. One segment scan (`segment.rs`) serves both formats, and `check decode` reports the matrices under `matrix_days`. Since B3 a header keeps each row's symbol (the tradingsymbol or the underlying), its spot token, a stock's lot size and each future's token, expiry and lot size, as tickvault's readers read them (`header.rs`'s two B3 tests compare every row with the manifest's `tickvault_reader.refs`).
- **Evidence:** all 386 files on `beonedge` decoded and matched tickvault's `scan_frames` ([a1-decode](market_data/reports/2026-10-30/a1-decode.md)); on 2026-10-31 all 518 files of the archive, the 69 STOCKS and 57 INDICES_FnO files among them, decoded with nothing refused whole, and 518 of 518 matched `scan_frames` ([b1-decode](market_data/reports/2026-10-31/b1-decode.md)).
- **Weakest files:** `chain/plan.rs`: a second read meeting another frame where the plan has one (line 172), and one of its 14 functions; `error.rs`: 1 of its 31 lines; `segment.rs`: a file that cannot be opened.
- **Open:** `DayColumns::holds`, `duplicates`, `refused_frames` and `axis_untrusted` are read only by tests until the run's day records (A4, A5). `MatrixFrame` and its accessors, and `scan_matrix_stream`, are read only by tests until B2's transcoder and B4's view over a run's several sources. Registration reads the matrix headers' rows since B3. The replay store fills `DayColumns` from B2.

### `ssp-core::registry`: security ids (A2 for index chains; the classifier's keys and `market` in A3; the matrices and their attributes in B3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `registry/key.rs` | 336 | 100% | `key.rs` 10 |
| `registry/bytes.rs` | 132 | 100% | `bytes.rs` 7 |
| `registry/record.rs` | 253 | 100% | `record.rs` 13 |
| `registry/log.rs` | 126 | 100% | `log.rs` 9 |
| `registry/table.rs` | 153 | 100% | `table.rs` 10 |
| `registry/writer.rs` | 163 | 88.52% (regions 74.48%, functions 55.56%) | `writer.rs` 10 |
| `registry/register.rs` | 314 | 96.73% | `register.rs` 11 |
| `registry/rebuild.rs` | 197 | 95.27% | `rebuild.rs` 8 |
| `registry/summary.rs` | 67 | 97.30% | `summary.rs` 3 |
| `registry/matrix.rs` | 210 | 100% | `matrix.rs` 8 |
| `registry/attributes.rs` | 52 | 100% | `attributes.rs` 3 |
| `registry/market.rs` | 254 | 97.19% (functions 78.95%) | `market.rs` 7 |
| `registry/error.rs` | 87 | 61.54% | none of its own |
| golden files | `tests/fixtures/registry/registry.v1.log`, `registry.v1.sensex.log`, `registry.v1.matrix.log` | | `golden.rs` 4, `golden_sensex.rs` 5, `golden_matrix.rs` 5 |

- **Does:** keys spelled from the exchange classifier (security-id-plan §2), dense ids from 1, `registry.v1.log` with CRC-32C records, the lock, torn tails truncated and bad records refused (a key whose exchange is not its underlying's classified one among them), registration in archive order with an unclassified index listed and given no key, the rebuild check, and each registered day's row of the market table (`market/daily/<UNDERLYING>.parquet`). **Since B3** `register_archive` takes each day's index chains, then its `INDICES_FnO` and `STOCKS` matrices (`matrix.rs`): every kept frame's own segment rows, each row's spot (an index's under its chain's id) then its futures; a row no key can hold refuses its day, and an `INDICES_FnO` row naming an unclassified index holds its day whole. A matrix batch writes `kite_token` and `lot_size` attribute records only for a value that differs from the last one recorded (`attributes.rs`), and the table keeps the latest value per id and name and each day record's ids by source and date.
- **Over the fixtures:** 245 ids on 5 source-days and a 28,516-byte log that the rebuild reproduces; with `tests/fixtures/sensex/` too, 260 ids on 6 source-days in 30,352 bytes, the second golden file; with `tests/fixtures/matrix/` too, 281 ids on 8 source-days with 45 attribute records in 36,325 bytes, the third.
- **Evidence:** all 390 index chain days on `beonedge` registered, 10,863 ids in a 1,581,892-byte log, which the rebuild reproduced ([a2-register](market_data/reports/2026-10-30/a2-register.md)).
- **Weakest files:**
  - `writer.rs`: 8 of its 18 functions and 49 of its 192 regions are never run.
  - `error.rs`: 10 of its 26 lines are never run.
  - `market.rs`: the row of an unclassified index's day (line 138), and 4 of its 19 functions.
  - `rebuild.rs` (95.27%): a matrix day that the archive refuses, or that waits unclassified, when derived again (lines 109 to 113), and A2's two lines for a log that cannot be read.
  - `register.rs` (96.73%): a folder that cannot be listed (lines 119 to 121).
- **Open:** A6's `registry_check` job calls `write_market_days` since the `product` track's `f3baf4d`, and reads `Registration.indices_found` and `Opened.created`, which only tests read before. It calls `register_archive` since B3, whose matrix refusals its summary lists (lines 99 to 121 of `jobs/registry.rs`, which no job test runs: the job's fixture archive holds no matrix). The attributes' history per id is read by nothing yet: `GET /market/instruments/{id}` is B9's and B10's.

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

### `ssp-core::catalogue`: what can be backtested (A3; the matrices' instruments in B3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `catalogue/build.rs` | 245 | 99.50% | `catalogue/build.rs` 5 |
| `catalogue/matrix.rs` | 236 | 97.08% | `catalogue/matrix.rs` 5 |
| `catalogue/reasons.rs` | 109 | 100% | through `catalogue/build.rs` and `catalogue/matrix.rs` |
| `catalogue/object.rs` | 71 | 100% | none of its own |

- **Does:** http-api §8's object for the index chains and India VIX, with its seven reasons, from the archive's listing, the registry, the classifier and the admin rows. **Since B3** (`matrix.rs`) a matrix source's instrument counts the registered days whose day record lists one of its ids: an index lists its `INDICES_FnO` spot (`canonical` false) and futures, an index only `INDICES_FnO` holds is listed with those two alone, and every stock follows the indices, NSE's, with its futures and its equity leg. Futures give `no_days`, `no_lot_size` (the earliest contract listed on the range's days with no `index_future` or `stock_future` row), `no_charge_rate` and `no_session` (`fo`); equity `no_days`, `no_charge_rate` (`equity_intraday`) and `no_session` (`cm`). The reasons are written once, in `reasons.rs`.
- **Open:** B10's `GET /api/feed/v1/underlyings` does not read it yet. Not run: the options' charges check with no date to make it on (`build.rs` line 203); in `matrix.rs`, futures of an index this release has no row for (lines 145 and 151, which a later release's registry could hold) and the no-date arms (156, 188).

### `ssp-core::access`: the Access JWT check (A6, the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `access/keys.rs` | 87 | 100% | `keys.rs` 8 |
| `access/token.rs` | 140 | 88.73% | `token.rs` 17 |

- **Does:** the Cloudflare Access check of [accounts-and-access](plans/next/accounts-and-access.md) §2. `jsonwebtoken` (with `aws_lc_rs`) checks only the RS256 signature against the team's key set; this module's own code checks the audience (a string or a list), the issuer, `exp`, `nbf` and `iat` with 60 s of leeway, refuses `alg: none` and every other malformed token as `malformed`, and lower-cases the email. The key set is fetched over rustls (`reqwest` 0.13.5), and fetched again for an unknown key id at most once a minute, after a failed fetch too.
- **Read by:** `ssp-app`'s gate, on every request but `/health` (A6). The feed's service tokens are B10's.
- **Weakest file:** `token.rs`: the names `AccessError::kind` gives seven of its refusals (lines 42 to 49) and one branch of a malformed header (line 134) are never run.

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
| `spec/strategy.rs` | 193 | 100% | through `backtest`'s tests |
| `spec/entries.rs` | 237 | 94.55% | through `backtest`'s tests |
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
| `backtest/input.rs` | 164 | 76.47% | none of its own |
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

### `ssp-app`: the service and its headless runners (A0 to A3; `check register`'s admin rows, market table and catalogue in B3; `check run` in A7)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `main.rs` | 74 | 98.28% | integration `binary.rs` 5 |
| `lib.rs` | 209 | 93.53% | |
| `config.rs` | 196 | 100% | unit `config.rs` 19 |
| `http.rs` | 173 | 99.03% | unit `http.rs` 10, integration `server.rs` 3 |
| `db.rs` | 41 | 100% | integration `migrations.rs` 7, `schema.rs` 1, `seeds.rs` 4 |
| `cli.rs` | 281 | 99.33% | unit `cli.rs` 13, `cli_run.rs` 4 |
| `check.rs` | 66 | 82.50% | integration `check.rs` 11 |
| `register.rs` | 328 | 94.32% | unit `register.rs` 3, integration `register.rs` 9, `register_matrix.rs` 2 |
| `register_report.rs` | 194 | 96.43% (functions 66.67%) | integration `register_market.rs` 3 |
| `admin_rows.rs` | 227 | 97.62% | unit `admin_rows.rs` 3 |
| `check_run.rs` | 374 | 91.53% (regions 84.41%, functions 75.76%) | integration `check_run.rs` 3 |
| `check_run_report.rs` | 103 | 30.30% | through `check_run.rs` |

- **Entry points:** serving on 47450 with `GET /health`; `ssp-app check decode` (index chains, and from B1 the stock and index F&O matrices) and `ssp-app check register` (from B3 every source of the archive, each source-day reported with its `source`, and the catalogue in its report), with the flags `--archive`, `--registry`, `--underlying` (any index folder's name, capital letters and digits, 1 to 31 bytes), `--from`, `--to`, and from B3 `--admin` (the admin rows file, a JSON object of tables by name, each row its columns by name) and `--data` (which needs `--admin`: the market row of every registered index day whose file has none, through the `registry_check` job's own `days_without_a_row` and `write`).
- **Weakest files (the `check` runners):** `check.rs`: a decode error other than a missing folder, a report that cannot be written, an unmeasured rate, and one argument of the summary line; `register.rs`: a failed registration, log read, market or catalogue step, or report write, and two arguments of the summary line; `register_report.rs`: an archive that cannot be listed, in two closures; `admin_rows.rs`: a charge row that names no instrument kind or component (lines 210 and 215). The summary lines' arguments are marked unrun although tests check those lines.
- **`check run`** (A7, the `product` track's): `ssp-app check run --archive --registry --admin --strategy --from --to --out [--adjustment]` runs a builder document through `backtest::run` with no database, over the registry folder `check register` left (read, never written) and the same admin rows file (it reads `market_sessions`, `lot_sizes` and `charge_rates`), per second, `next_touch`, with no capital, plan or untrusted day; it writes the run under `<out>/run/` and reports on stdout the days run, traded and left out, the base view's metrics, one adjustment's (settings as `run_adjustments` stores them), the rows used, the largest open day's heap bytes (each run day opened again after the run) and `VmHWM`. Its test runs example A through the `builder_run` job and through the binary with the admin tables dumped from that database by the manual's query: the base metrics, days, `left_out`, rows and the adjustment's metrics are equal.
- **Weakest files (`check run`):** `check_run_report.rs` (30.30%): every refusal but `not_backtestable` (`invalid`, `unsupported`, `catalogue_range`, `over_budget`, `archive`, `results`, `stopped`) is mapped by no test; `check_run.rs` (91.53%): an archive with no `INDICES/`, a run folder that cannot be made or finished, a day that cannot be opened again, a report that cannot be written, and parts of the summary line.
- **The schema:** `migrations/0001_init.sql` (every table) and `0002_seed_costs.sql` (sessions, index lots and charges, all unverified). They are migrated at start and tested by the integration tests above.

### `ssp-app`: accounts, jobs, runs and results (A6, the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `admin/console.rs` | 199 | 93.38% (regions 79.17%) | |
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
| `catalogue.rs` | 96 | 98.15% | |
| `clock.rs` | 14 | 100% | |
| `db/adjustments.rs` | 95 | 96.55% | |
| `db/admin_rows.rs` | 273 | 95.59% | |
| `db/attempts.rs` | 66 | 100% | |
| `db/audit.rs` | 39 | 100% | |
| `db/caller.rs` | 142 | 100% | |
| `db/feed_role.rs` | 193 | 100% | unit `db/feed_role.rs` 3 |
| `db/page.rs` | 118 | 100% | unit `db/page.rs` 4 |
| `db/runs.rs` | 328 | 98.81% | |
| `db/sessions.rs` | 95 | 100% | |
| `db/settings.rs` | 26 | 100% | |
| `db/shares.rs` | 160 | 97.35% | |
| `db/strategies.rs` | 259 | 97.38% | |
| `db/tables.rs` | 270 | 94.76% | |
| `db/trials.rs` | 52 | 100% | |
| `db/users.rs` | 179 | 100% | |
| `http/adjustments.rs` | 329 | 88.62% (functions 57.14%) | |
| `http/error.rs` | 188 | 97.03% | unit `http/error.rs` 5 |
| `http/extract.rs` | 55 | 96.30% | |
| `http/filters.rs` | 315 | 97.92% | unit `http/filters.rs` 4 |
| `http/jobs.rs` | 142 | 95.96% | |
| `http/market.rs` | 53 | 100% | |
| `http/results.rs` | 338 | 97.67% | |
| `http/rows.rs` | 151 | 99.26% | |
| `http/runs.rs` | 358 | 98.61% | |
| `http/shares.rs` | 104 | 98.48% | |
| `http/strategies.rs` | 308 | 97.17% | |
| `jobs/analysis.rs` | 78 | 98.51% | |
| `jobs/builder.rs` | 347 | 95.62% | |
| `jobs/charged.rs` | 201 | 94.74% (functions 73.08%) | unit `jobs/charged.rs` 1 |
| `jobs/hold.rs` | 64 | 100% | unit `jobs/hold.rs` 6 |
| `jobs/market.rs` | 165 | 95.73% | unit `jobs/market.rs` 3 |
| `jobs/queue.rs` | 399 | 99.03% | unit `jobs/queue.rs` 2 |
| `jobs/registry.rs` | 149 | 76.67% (regions 70.00%, functions 57.14%) | |
| `jobs/runner.rs` | 311 | 87.86% | |

The integration tests of these files (`tests/integration/app/`, 121): `access.rs` 5, `adjustments.rs` 2, `admin_forms.rs` 6, `admin_users.rs` 6, `builder.rs` 6, `console.rs` 5, `feed_role.rs` 3, `hold.rs` 9, `isolation.rs` 5, `jobs.rs` 6, `lapsed.rs` 2, `login.rs` 6, `market_days.rs` 4, `open.rs` 1, `queue.rs` 12, `results.rs` 4, `runs.rs` 7, `runs_reads.rs` 3, `secrets.rs` 1, `seed.rs` 4, `sessions.rs` 9, `strategies.rs` 8, `teardown.rs` 1, `underlyings.rs` 5 and `worker_files.rs` 1. `worker_files.rs` writes the worker's fixtures with `ssp-core`'s writers and fails when the committed bytes under `tests/python/fixtures/results/` differ. `teardown.rs` tests the test support: a test that fails before its own drop still drops its database.

- **Does:**
  - **Accounts** ([accounts-and-access](plans/next/accounts-and-access.md)): every request but `/health` needs the Access JWT (`ssp-core::access`), or, with `SSP_REQUIRE_ACCESS=false` on a loopback address only, the development sign-in as `SSP_DEV_ACCESS_EMAIL`; then the app's own session, bound to the account's email. Passwords are Argon2id (m=19456, t=2, p=1). A session is a 32-byte cookie stored as its SHA-256, with a CSRF token on every write. Failed sign-ins lock a username and an address. The admin is seeded at the first start from `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL`, and creates every other account with a one-time password.
  - **Isolation:** every read takes the caller (the owner, a grantee of a shared run, or the admin, read-only and audited as `admin_opened`), and every write the owner; another user's row answers 404, as a missing one does.
  - **Jobs:** the queue in Postgres (`NOTIFY ssp_jobs`; claims under one advisory lock with `SKIP LOCKED` and the limits in `settings`; 60 s leases renewed every 20 s; a lapsed lease claimed again until `max_attempts`, the run or the analysis it was for mirrored in the same transaction, B6's `526140e` for analyses). The runner's 1 s tick holds every job while either exchange's session is open, stops a running job at the open and queues it again, puts back unstarted a job it claimed just before the open, and acts on a cancel within a tick. `registry_check` is queued at start and after each close. `GET /market/status`, `GET /jobs` and the job stream (server-sent events) show them.
  - **`registry_check`** registers the archive's new days, writes each registered day's row of `market/daily/<UNDERLYING>.parquet` with the risk-free rate in force (a day whose columns cannot be opened gets no row, and the job's progress says why), and rebuilds the catalogue. A risk-free rate entered or corrected queues one that rewrites the rows that rate covers.
  - **The feed's role** is made at start from `SSP_FEED_DATABASE_URL`'s user, with `SELECT` on its four tables and nothing else.
  - **The admin's rows:** risk-free rates (with the reminder when the latest is more than a week old or none is entered), holidays and brokerage plans, each change audited. The dashboard's plain forms are `/admin/users`, `/admin/rates`, `/admin/holidays` and `/admin/costs`.
  - **Strategies** are saved as immutable versions and validated by `spec`; `validate` also checks the underlying against the catalogue.
  - **The catalogue** (`GET /api/v1/market/underlyings`) is answered from a snapshot in memory, rebuilt after each `registry_check`.
  - **Runs:** `POST /runs` checks the fields, the caller's version, `spec`'s run checks, the data mode, the fill model, a locked hold-out and the catalogue, in that order, then writes the run and its job in one transaction. The builder runner calls `backtest::run` on a blocking thread with a stop flag, renames the run's folder when it is done, and in one transaction marks the run done with its metrics, records its trial and queues its analysis.
  - **Results** are read from the run's folder under a view (`?adjustment`), with filters, sorting and an offset cursor. **Adjustments** are computed in the request by `ssp-core::adjust`, with the charge and brokerage rows the run was charged with, kept in its job's done summary (`jobs/charged.rs`): each new setting is one trial with its own analysis, and a repeated one records none. The summary also keeps the lot-size rows the run's fills used, as they were (`lot_size_rows`, A7's review), which the results page names while unverified.
- **Entry points:** the routes A6 built of [http-api](plans/next/http-api.md) §2 to §4 and §8 to §10: `auth/identity`, `login`, `logout`, `me` and `change-password`; `admin/users`, `admin/risk-free-rates`, `admin/holidays` and `admin/brokerage-plans`; `strategies` with `validate`, `schema` and versions; `runs`, a run, its `cancel`, `metrics`, `daily`, `trades`, `fills`, `equity`, `events`, `adjustments` and `shares`, and `shared`; `market/status`, `market/underlyings`, `jobs` and `jobs/stream`. The subcommands `ssp-app admin reset-password` (it prompts twice with echo off and never takes the password as an argument) and `ssp-app admin set-email <email>`.
- **Weakest files:**
  - `jobs/registry.rs` (76.67%): a registration or market write that fails, a catalogue rebuild that fails, an archive with no `INDICES/`, a refused day's entry in the job's progress, and three arguments of its summary line.
  - `jobs/runner.rs` (87.86%): a listener that fails (the runner then polls), a job that cannot be marked running, put back or settled, a lease lost or not renewed, and a job that is no longer the runner's when it ends.
  - `http/adjustments.rs` (88.62%, functions 57.14%): the sorting of the weekday, excluded-date and regime lists (the tests send DTE lists), an unset `SSP_APP_DATA_DIR`, and the race in which another request stores the same setting first.
- **Closed by A6,** of the "Open" notes above: `write_market_days` (`f3baf4d`); `build_catalogue` (`45bf79e`); the `tables` enums' `from_name`, read by the loaders of lot sizes, charge rates and brokerage plans (`45bf79e`, `f3baf4d`); `PartialFolder` (`b64c068`, `a3c22d0`); `check_underlying` (`b64c068`, `d9f2433`); `backtest::run` and `FillModel::from_name` (`b64c068`); and the adjustment routes over `adjust` (`a3c22d0`). Those sections keep their tracks' words until those tracks record them again.
- **Open:** `DELETE /runs/{id}`, `breakdown`, `compare` and `format=arrow`; the catalogue rebuilt on an admin change of lot sizes, charges or sessions, whose routes are B9's; strategy copies (B9); a user's request for an analysis and the routes that serve its outputs (http-api §6, B7); sweeps, walk-forwards and the hold-out's routes (B7); the risk-free rate in a run's Greeks (B5); `SSP_MAX_EVENTS_PER_RUN`, which nothing reads yet; and `registry_check`'s memory on a real archive day, not measured.

### `ssp-feed`: the market data API (A0 skeleton)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `main.rs` | 28 | 96.30% | integration `binary.rs` 2 |
| `lib.rs` | 28 | 89.47% | |
| `config.rs` | 43 | 100% | unit `config.rs` 4 |
| `http.rs` | 28 | 100% | unit `http.rs` 2, integration `server.rs` 1 |

- **Entry point:** serving on 47451 with `GET /health`. Nothing else is built (B10).

### `python/ssp_worker`: the analytics worker (A0 scaffold, B6, the `product` track's)

| File | Lines | Statements covered | Tests |
| --- | --- | --- | --- |
| `__main__.py` | 111 | 88% of 66 | `test_main.py` 11 |
| `supervisor.py` | 318 | 90% of 210 | `test_supervisor.py` 15, `test_hold.py` 3, `test_limits.py` 5 |
| `jobs.py` | 136 | 99% of 67 | `test_jobs.py` 9 |
| `market_hours.py` | 64 | 100% of 47 | `test_market_hours.py` 9 |
| `child.py` | 159 | 73% of 102 | `test_child.py` 8, `test_child_audit.py` 1, `test_limits.py` 2 |
| `inputs.py` | 175 | 100% of 75 | `test_inputs.py` 21 |
| `report.py` | 118 | 93% of 70 | through the child's and the supervisor's |
| `series.py` | 16 | 100% of 6 | `test_series.py` 2 |
| `analyses/permutation.py` | 70 | 95% of 41 | `analyses/test_permutation.py` 8 |
| `analyses/base.py`, `analyses/__init__.py` | 35 | 100% of 26 | |
| `figures/distribution.py` | 32 | 100% of 12 | through `test_child.py` |
| fixtures | `tests/python/fixtures/results/`, written by `ssp-core` (`worker_files.rs`) | | |

- **Does:** [analytics-worker](engine/next/analytics-worker.md) §4 to §6 for a run's view. `python -m ssp_worker` claims `analysis` jobs only, under `ssp-app`'s claim lock and `max_analysis_jobs` (seeded from `SSP_MAX_ANALYSIS_JOBS`), leases them for 60 s and renews them every 20 s, wakes on `LISTEN ssp_jobs` or its 1 s tick, and claims nothing while either exchange's session in force is open; a child running at the open is stopped and its job queued as `requeued_at_open`. For each job it clears what an earlier attempt left beside `view/`, writes `job.json` and starts `python -I -m ssp_worker.child` in a fresh environment. The child sets its limits from `job.json` once its libraries are loaded (RLIMIT_AS, RLIMIT_CPU, RLIMIT_NOFILE 256, RLIMIT_FSIZE 2 GiB, RLIMIT_CORE 0), reads only `job.json` and its view, runs each analysis in its own `try`, and writes `report.json`, `tables/`, `figures/` and `manifest.json`. The supervisor checks them, kills a child past its wall clock, names each limit in the job's error, and mirrors the job into its `analyses` row. The one analysis is the sign-flip permutation test of the mean daily net P&L (SciPy's, exact when the 2^n flips fit in 9,999 reps), with its null distribution's quantiles and a Plotly figure.
- **Evidence:** over the engine's example days and example A, a run and an adjustment each gave one analysis, done by the worker, and the base view analysed again gave byte-identical `report.json`, table and figure (the engine's build log, B6).
- **Weakest file:** `child.py` (73%): its `main`, the limits and the exits run only in the child's own process, which the tests start but coverage does not follow.
- **Open:** the market table and the ledger as inputs, sweeps' and walk-forwards' analyses, a user's request and the rest of §7's analyses and figures (B7); the dashboard drawing the figures (B8).

### `ui/`: the dashboard (the A0 scaffold, the admin's plain forms in A6, A7's pages)

| Part | Files | Lines | Lines covered | Tests (Vitest) |
| --- | --- | --- | --- | --- |
| shell and session | `main.tsx`, `router.tsx`, `pages/shell/` (`AppShell`, `RequireSession`, `MarketBanner`), `pages/login/` (`LoginPage`, `ChangePasswordPage`), `pages/home/HomePage`, `api/client.ts`, `api/types.ts`, `api/queries/session.ts`, `api/queries/health.ts`, `format/time.ts` | 754 | 100%, but `RequireSession` 90% | `router` 1, `pages/shell/AppShell` 4, `pages/login/LoginPage` 5, `ChangePasswordPage` 2, `pages/home/HomePage` 3, `api/client` 5 |
| the builder | `builder/` (`draft.ts`, `fields.tsx`, `BuilderForm.tsx`, `LegRows.tsx`, `UnderlyingPicker.tsx`), `pages/strategies/` (`StrategyEditorPage`, `StrategyListPage`), `api/queries/strategies.ts` | 911 | 97.77%: `BuilderForm` 90.62%, `UnderlyingPicker` 94.73% | `builder/draft` 7, `builder/UnderlyingPicker` 2, `builder/StrategyEditorPage` 7, `pages/strategies/StrategyListPage` 1 |
| run setup and jobs | `pages/runs/RunSetupPage.tsx`, `pages/runs/baseView.ts`, `pages/jobs/JobsPage.tsx`, `api/queries/runs.ts` | 364 | `RunSetupPage` 98.07%, the rest 100% | `pages/runs/RunSetupPage` 5, `pages/jobs/JobsPage` 4 |
| results | `pages/runs/RunResultPage.tsx`, `results/` (`Tiles`, `Charts`, `TradeTable`, `AdjustmentsPanel`), `api/queries/results.ts`, `format/rupees.ts` | 661 | `RunResultPage` 95.23%, the rest 100% | `pages/runs/RunResultPage` 5, `results/Tiles` 4, `results/Charts` 3, `results/AdjustmentsPanel` 4, `format/rupees` 4 |
| admin (A6) | `pages/admin/` (`AdminUsersPage`, `AdminRatesPage`, `AdminHolidaysPage`, `AdminCostsPage`, `Problems`, `RateReminder`), `api/queries/admin.ts` | 464 | 100% | `pages/admin/` 10 |

- **Sizes:** `ui/src/` holds 3,154 lines of TypeScript and 383 of CSS (`styles/`: `tokens.css` and a module per feature: `shell`, `home`, `login`, `admin`, `builder`, `results`). Test helpers: `tests/setup.ts`, `tests/pages/admin/serve.tsx`, `tests/support/routed.tsx` (the app's router over a stubbed `fetch`), `tests/builder/catalogue.ts`, `tests/results/fixtures.ts`.
- **Does** (A7, [dashboard](plans/next/dashboard.md) §2, §4 to §8): sign-in, with the Google email shown and a mismatched one named, and the first-password change; every other page behind the session; the market-hours banner from `GET /market/status`, every minute. The builder edits A5's document (the underlying, the entry at a time or within a range, the exit and no-re-entry times, the DTE filter by the chips 0 to 6 with further DTEs to 40 or every DTE, the weekday and VIX filters, the excluded dates, legs by ATM, ITM n, OTM n or an exact strike with stop-loss, target, `check_on`, re-entries at cost and momentum, the overall MTM stop, the slippage percentage), validates and saves it; its underlying picker lists the catalogue's underlyings in its order and disables each the builder cannot run, with the catalogue's reasons. Run setup reads the catalogue for the range typed and turns Start off with its reasons. The jobs list shows progress, a held job's start and a job requeued at the open, and links each run to its result. The results page names its view and shows the headline tiles with their sample sizes, a banner naming each unverified lot-size and charge row the run used, equity, underwater and daily P&L as SVG, and the trade list filtered by DTE and weekday; the adjustments panel posts data-model §2's settings and switches the page to the adjustment.
- **End to end:** `tests/e2e/smoke.spec.ts` (sign in, the health) and `tests/e2e/journey.spec.ts` (build-order A7's journey), against `ssp-app` over `tests/fixtures/examples`; `tests/e2e/serve.sh` makes the run's own database (`ssp_test_<32 hex>`) and data folder and drops them when Playwright stops it.
- **Weakest files:** `BuilderForm.tsx` (90.62%): the range entry's From and To fields and the underlying picker's change (lines 41, 42 and 180); `RequireSession.tsx` (90%): an answer of `auth/me` other than 401; `RunResultPage.tsx` (95.23%): a run that cannot be read. Branches are 89.43% in all; `TradeTable.tsx`'s 72.72% are its empty cells (a trade with no exit, no charges or no net).
- **Open** (not A7's, [the platform's build log](plans/build-log.md) A7): the Parameters section and the option chain panel, the run calendar, sharing, compare, sweeps, replays, analyses and their figures, and the admin pages B9 adds.

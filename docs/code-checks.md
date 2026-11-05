# Code checks

**The code as last verified, and the one place its checks are recorded.** Each verification of changed code replaces this page whole; nothing is appended. While the fingerprint matches, this page is the verification: re-run nothing ([RULES.md](../RULES.md), "The code-check record").

## The fingerprint

| | |
| --- | --- |
| **Code fingerprint** | `58b59d3` (`58b59d32dc5749cccb8febb27b0c96a6f75115cb`), the last code commit on `main`. |
| **Verified by** | One 31-entry close sweep at a03496a, plus 8 changed-PRODUCT-code refresh entries at 58b59d3. No whole-sweep retry. Unchanged core/feed, Python/UI, release and dependency checks are retained against identical hashes; b04a0ad/34238a0 are documentation-only. [Immutable evidence](market_data/reports/2026-11-03/b4-data.md) records every command, exit and hash. |
| **Recorded** | 2026-11-03, B4 DATA part only: every measured table replaced, new source files included, DATA archive/clock/view prose updated. ENGINE/PRODUCT behavior prose remains their last closed milestones' historical description until their own closes; current tables and [file inventory](market_data/reports/2026-11-03/b4-data/file-inventory.json) are authoritative for measurements. B4's ENGINE fills/runs and PRODUCT replay sessions remain unfinished. SRC-7/SPEC-5 are confirmed as built; SIM-6/SIM-7 are decided but still await ENGINE implementation. No question is open; next36. |
| **Stale when** | the command below prints anything other than `58b59d3`; compare changed code paths before rechecking them. |

```bash
git log -1 --format=%h -- crates python ui tests migrations docker config release_manager .github Cargo.toml Cargo.lock rust-toolchain.toml .dockerignore ':(exclude)*.md'
```

## The checks

| Check | Result |
| --- | --- |
| Formatting | pass: workspace baseline, then `cargo fmt --check -p ssp-app` on changed code |
| Strict clippy (`-D warnings`) | pass: workspace baseline, then `cargo clippy --locked -p ssp-app --all-targets -- -D warnings` on changed code |
| `cargo audit --json` | pass; no vulnerabilities. Existing informational RUSTSEC-2024-0436 (`paste`) remains non-blocking; exact advisory/dependency counts in the [log](market_data/reports/2026-11-03/b4-data/checks/cargo-audit.log). |
| `cargo test --locked` | **1073 passed**, 0 failed, 0 ignored; exact-fingerprint landing proof reused |
| Rust coverage (workspace baseline; changed `ssp-app` refreshed with `cargo llvm-cov -p ssp-app`, other packages unchanged) | **lines 97.18% (21495/22119; 624 missed)**; regions 93.94% (33631/35800; 2169 missed); functions 96.07% (2760/2873; 113 missed). Totals sum current per-file measurements; both runs passed the 80% line gate |
| Python: `uv run --locked --no-sync ruff check` | all checks passed |
| Python: `pytest ../tests/python --cov=ssp_worker --cov-fail-under=80` | **94 passed**; **90.72%** (655/722; 67 missed); one combined test/coverage run |
| Dashboard: `npm run typecheck` | pass |
| Dashboard: `npm audit --omit=dev --audit-level=high --json` | pass, 0 vulnerabilities |
| Dashboard: `npm run coverage` | **76 passed in 21 files**; statements 99.06% (741/748; 7 missed), branches 89.43% (525/587; 62 missed), functions 98.84% (343/347; 4 missed), **lines 98.98% (683/690; 7 missed)**; one combined test/coverage run |
| Dashboard: `npm run build` | pass; artifact sizes in the [build log](market_data/reports/2026-11-03/b4-data/checks/ui-build.log) |
| End to end (Playwright, against `ssp-app`) | **2 passed**, 0 failed/skipped/flaky; its own fixture database/data and listener, no shared server reused |
| Release scripts: `bash -n`, ShellCheck `-x -S error`, path contract, `status.sh --do validate` | pass on 17 scripts; portable ShellCheck 0.11.0, no installation/system changes |
| Both env examples' keys | equal: 33 each; no env/example code changed |
| Postgres and E2E lifecycle | database ready, retained; `ss` confirms no listener after Playwright, not a TIME_WAIT bind test |
| Diff whitespace and measured code hashes | pass; working code clean and unchanged throughout the sweep |
| Images and `beonedge` | not run or required for this DATA part; no deploy/export/push or gate closure |

All exact commands, exits, timestamps, hashes and file coverage are in [verification.json](market_data/reports/2026-11-03/b4-data/verification.json) and [coverage-rust.json](market_data/reports/2026-11-03/b4-data/coverage-rust.json). No unchanged assertion proof was repeated.

## The test suites

| Suite | Where | Tests |
| --- | --- | --- |
| `ssp-core` unit | `tests/unit/core/` | 699 |
| `ssp-app` unit | `tests/unit/app/` | 126 |
| `ssp-app` integration (Postgres) | `tests/integration/app/` | 239 |
| `ssp-feed` unit | `tests/unit/feed/` | 6 |
| `ssp-feed` integration | `tests/integration/feed/` | 3 |
| Python worker (Postgres) | `tests/python/ssp_worker/` | 94 |
| Dashboard (Vitest) | `ui/tests/` | 76 in 21 files |
| End to end (Playwright) | `ui/tests/e2e/` | 2 |

## The modules

Lengths are the measured source-file lines; coverage is the current executable-line count, never inferred from file length. Rust test cells count direct functions in each mirror and its nested mirrors, not the whole suite. Python cells use cases collected in the saved pytest run; shared limit tests appear beside both readers and are not added twice to the suite total. The [complete inventory](market_data/reports/2026-11-03/b4-data/file-inventory.json) includes every checked code path (tests, helpers, declarations, configuration, scripts and fixtures); [measured tables](market_data/reports/2026-11-03/b4-data/measured-tables.json) retain all per-file counts. Declaration-only files, entry points excluded by the configured coverage, CSS and fixtures are not falsely marked covered.

ENGINE/PRODUCT behavior and gap prose below is intentionally retained from their prior closes, not a claim that their ongoing Stage B work is complete. Only DATA's changed modules are restated here.

Workspace declaration: `crates/ssp-core/src/lib.rs`, 17 lines, no executable coverage; crate build scripts are in the complete inventory.

### `ssp-core::archive`: reading tickvault's files (A1; `chain::axes` in A2; `DayColumns` in A3; the matrices in B1; their headers' rows in full in B3; matrix day projections and reread fingerprints in B4 DATA)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `archive/chain/axes.rs` | 113 | 100.00% (77/77; 0 missed) | `core/archive/chain/axes.rs` 5 |
| `archive/chain/columns.rs` | 137 | 100.00% (45/45; 0 missed) | `core/archive/chain/columns.rs` 2 |
| `archive/chain/day.rs` | 226 | 100.00% (131/131; 0 missed) | `core/archive/chain/day.rs` 9 |
| `archive/chain/frame.rs` | 177 | 100.00% (125/125; 0 missed) | `core/archive/chain/frame.rs` 11 |
| `archive/chain/header.rs` | 119 | 100.00% (86/86; 0 missed) | `core/archive/chain/header.rs` 6 |
| `archive/chain/mod.rs` | 7 | no executable lines | through module/integration tests |
| `archive/chain/plan.rs` | 277 | 96.83% (214/221; 7 missed) | `core/archive/chain/plan.rs` 9 |
| `archive/chain/scan.rs` | 204 | 99.32% (145/146; 1 missed) | `core/archive/chain/scan.rs` 13 |
| `archive/check.rs` | 319 | 100.00% (178/178; 0 missed) | `core/archive/check.rs` 9 |
| `archive/error.rs` | 93 | 96.77% (30/31; 1 missed) | through module/integration tests |
| `archive/framing.rs` | 108 | 100.00% (63/63; 0 missed) | `core/archive/framing.rs` 8 |
| `archive/layout.rs` | 299 | 100.00% (190/190; 0 missed) | `core/archive/layout.rs` 12 |
| `archive/matrix/columns.rs` | 127 | 100.00% (36/36; 0 missed) | `core/archive/matrix/columns.rs` 3 |
| `archive/matrix/day.rs` | 187 | 99.20% (124/125; 1 missed) | `core/archive/matrix/day.rs` 7 |
| `archive/matrix/frame.rs` | 223 | 100.00% (170/170; 0 missed) | `core/archive/matrix/frame.rs` 9 |
| `archive/matrix/header.rs` | 112 | 100.00% (66/66; 0 missed) | `core/archive/matrix/header.rs` 7 |
| `archive/matrix/mod.rs` | 11 | no executable lines | through module/integration tests |
| `archive/matrix/plan.rs` | 252 | 97.10% (201/207; 6 missed) | `core/archive/matrix/plan.rs` 7 |
| `archive/matrix/report.rs` | 99 | 100.00% (50/50; 0 missed) | `core/archive/matrix/report.rs` 4 |
| `archive/matrix/scan.rs` | 120 | 100.00% (71/71; 0 missed) | `core/archive/matrix/scan.rs` 6 |
| `archive/mod.rs` | 14 | no executable lines | through module/integration tests |
| `archive/order.rs` | 38 | 100.00% (16/16; 0 missed) | `core/archive/order.rs` 6 |
| `archive/segment.rs` | 244 | 99.36% (155/156; 1 missed) | through module/integration tests |
| `archive/source.rs` | 22 | 100.00% (6/6; 0 missed) | `core/archive/source.rs` 4 |
| `archive/wire.rs` | 145 | 100.00% (98/98; 0 missed) | `core/archive/wire.rs` 9 |

- **Does:** framing and streaming zstd; schemas 1 and 2; `.pN` segments merged by the one timestamp rule; malformed frames refused; schema-1 days `axis_untrusted`; a streaming axis reader that never holds a day; the underlying as its folder's name, ordered by its bytes. **`DayColumns`** holds a day as the columns a run reads, 4 bytes a cell, a value that does not fit kept whole beside its column. It is built in two streaming reads, and its size, [simulator](engine/next/simulator.md) §2's formula, is known before any cell exists.
- **The matrices** (B1): the STOCKS and INDICES_FnO headers and frames (four legs, each eleven columns and five depth levels of six), refused at their first fault (`depth_levels` among them), a future slot beyond its row's futures read as unknown, and a day's `.pN` segments merged by the one timestamp rule, each frame against its own segment's header. One segment scan (`segment.rs`) serves both formats, and `check decode` reports the matrices under `matrix_days`. Since B3 a header keeps each row's symbol (the tradingsymbol or the underlying), its spot token, a stock's lot size and each future's token, expiry and lot size, as tickvault's readers read them (`header.rs`'s two B3 tests compare every row with the manifest's `tickvault_reader.refs`).
- **Evidence:** all 386 files on `beonedge` decoded and matched tickvault's `scan_frames` ([a1-decode](market_data/reports/2026-10-30/a1-decode.md)); on 2026-10-31 all 518 files of the archive, the 69 STOCKS and 57 INDICES_FnO files among them, decoded with nothing refused whole, and 518 of 518 matched `scan_frames` ([b1-decode](market_data/reports/2026-10-31/b1-decode.md)).
- **B4 DATA:** `MatrixDay`/`MatrixPlan` project selected symbols and columns in two streaming reads, with 8-byte matrix cells, level-0 touch, each segment's own rows/expiries and explicit absent slots/rows. Both chain and matrix planners validate source-header identity before projection and the complete streaming segment SHA-256 before returning a day (`7d2cd43`); unchanged entries or byte lengths cannot hide changed prices, unselected cells or discarded frames. No raw-day buffer or persisted format was added.
- **Remaining coverage:** current missed-line/function counts are in the tables and [coverage evidence](market_data/reports/2026-11-03/b4-data/coverage-rust.json), not inferred from source-file length.
- **Open:** the persisted store is still B2; its reader will fill the same chain/matrix day forms. Matrix projection now reads `MatrixFrame` and `scan_matrix_stream`; DATA's built view does not close ENGINE's matrix runs. SRC-7 keeps any day with a schema-1 segment `axis_untrusted` whole, as A1 built; no axis reconstruction or policy change occurred.

### `ssp-core::registry`: security ids (A2 for index chains; the classifier's keys and `market` in A3; the matrices and their attributes in B3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `registry/attributes.rs` | 52 | 100.00% (30/30; 0 missed) | `core/registry/attributes.rs` 3 |
| `registry/bytes.rs` | 132 | 100.00% (89/89; 0 missed) | `core/registry/bytes.rs` 7 |
| `registry/error.rs` | 87 | 61.54% (16/26; 10 missed) | through module/integration tests |
| `registry/key.rs` | 336 | 100.00% (212/212; 0 missed) | `core/registry/key.rs` 10 |
| `registry/log.rs` | 126 | 100.00% (69/69; 0 missed) | `core/registry/log.rs` 9 |
| `registry/market.rs` | 254 | 97.19% (173/178; 5 missed) | `core/registry/market.rs` 7 |
| `registry/matrix.rs` | 210 | 100.00% (127/127; 0 missed) | `core/registry/matrix.rs` 8 |
| `registry/mod.rs` | 29 | no executable lines | `core/registry/golden.rs` 4, `core/registry/golden_matrix.rs` 5, `core/registry/golden_sensex.rs` 5 |
| `registry/rebuild.rs` | 197 | 95.27% (141/148; 7 missed) | `core/registry/rebuild.rs` 8 |
| `registry/record.rs` | 253 | 100.00% (158/158; 0 missed) | `core/registry/record.rs` 13 |
| `registry/register.rs` | 314 | 96.73% (207/214; 7 missed) | `core/registry/register.rs` 11 |
| `registry/summary.rs` | 67 | 97.30% (36/37; 1 missed) | `core/registry/summary.rs` 3 |
| `registry/table.rs` | 153 | 100.00% (110/110; 0 missed) | `core/registry/table.rs` 10 |
| `registry/writer.rs` | 163 | 88.52% (108/122; 14 missed) | `core/registry/writer.rs` 10 |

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
| `calendar/days.rs` | 85 | 100.00% (58/58; 0 missed) | `core/calendar/days.rs` 12 |
| `calendar/market.rs` | 68 | 100.00% (38/38; 0 missed) | `core/calendar/market.rs` 12 |
| `calendar/mod.rs` | 2 | no executable lines | through module/integration tests |

- **Open:** `IndexDay::error` is read only by tests until A6's listing. A6's hold and its jobs route (`f11a2f7`) read `MarketHours.date`, `MarketHours.trading_day` and `MarketState::Open`'s `closes`, and `greeks` reads `SessionRow.expiring_index_close`.

### `ssp-core::exchange` and `ssp-core::tables`: the classifier and the admin rows (A3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `exchange.rs` | 63 | 100.00% (25/25; 0 missed) | `core/exchange.rs` 4 |
| `tables.rs` | 304 | 100.00% (131/131; 0 missed) | `core/tables.rs` 7 |

- **Does:** the one exchange classifier (BANKEX and SENSEX on BSE; the other indices and India VIX on NSE; every stock NSE's; an index with no row none), and the six admin tables' rows as data, each with the lookup of the row in force.
- **Open:** A6's loader of the session and holiday rows (`f11a2f7`) reads `Exchange::from_name` and `Segment::from_name`; the other `tables` enums' `from_name`, and the `tables` enums' `ALL`, are read only by tests until A6 loads the other tables. `SessionRow.id` and `.verified` have no reader planned yet.

### `ssp-core::clock`, `view` and `greeks`: a run's days, what a strategy sees, IV and Greeks (A3; multi-source view, bars/warm-up and controls in B4 DATA)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `clock.rs` | 127 | 100.00% (53/53; 0 missed) | `core/clock.rs` 6, `core/clock/replay.rs` 11, `core/clock/sources.rs` 4 |
| `clock/replay.rs` | 178 | 100.00% (105/105; 0 missed) | `core/clock/replay.rs` 11 |
| `clock/sources.rs` | 103 | 97.96% (48/49; 1 missed) | `core/clock/sources.rs` 4 |
| `greeks.rs` | 214 | 100.00% (136/136; 0 missed) | `core/greeks.rs` 9 |
| `view.rs` | 263 | 100.00% (176/176; 0 missed) | `core/view.rs` 9, `core/view/bars.rs` 10, `core/view/bars/volume.rs` 8, `core/view/matrix.rs` 7, `core/view/series.rs` 4, `core/view/warmup.rs` 7, `core/view/warmup/identity.rs` 7 |
| `view/bars.rs` | 186 | 100.00% (110/110; 0 missed) | `core/view/bars.rs` 10, `core/view/bars/volume.rs` 8 |
| `view/matrix.rs` | 97 | 100.00% (58/58; 0 missed) | `core/view/matrix.rs` 7 |
| `view/series.rs` | 188 | 99.30% (142/143; 1 missed) | `core/view/series.rs` 4 |
| `view/warmup.rs` | 120 | 85.56% (77/90; 13 missed) | `core/view/warmup.rs` 7, `core/view/warmup/identity.rs` 7 |

- **Does:** `Clock<S: Opens>` retains the chain defaults and accepts `Sources` opening the selected chain/matrices as one `Arc<SourceDays>`, all planned under the explicit aggregate budget before cells exist, with at most two open days. `View<D: Holds>` independently recomputes each source at or before *t*, including rewinds; exact gaps remain absent, snapshots retain their own ages, and visible-header slots/expiries map to B3 ids.
- **Bars and warm-up:** source-specific `PriceSeries`, 09:15-aligned derived bars, actual captured volume independent of LTP, falls/unknown endpoints kept unknown, gaps counted and only session-cut windows partial. Tracks expose only closed prefixes and stay unknown until their lookback is ready. `warm_up` reads unique prior dates newest first, one prior day beside the active day, retaining chronological recent history without trading/advancing today; dates, per-date/series closes and relative chain underlyings are validated, missing sources named, cross-expiry relative history and explicit matrix series preserved.
- **Replay control:** one owned day bounded by captured source seconds, paused step and bounded seek, exact nanosecond fractions at 1/2/5/10/30/60, end pause and backward-move metadata. No session/coalescing/strategy reset is implemented here. Black-76 remains through `blackscholes`, with visible-frame Greeks covered by the retained boundary proof.
- **Evidence:** [DATA's scoped checklist](market_data/reports/2026-11-03/b4-data.md#the-scoped-checklist), [all 80 retained assertion proofs](market_data/reports/2026-11-03/b4-data/assertion-proofs.json) and the approved original-review/focused-follow-up captures; no broad review or assertion rerun.
- **Open:** indicator/expression/interpreter wiring and a run's Greek-rate row/cache remain ENGINE's B5 work; PRODUCT still owns replay sessions, publication, event delivery, market-hours refusal and seek re-execution. B2's store and C1's broker-candle close remain separate. DATA's clock/view contract is built; overall B4 is unfinished.

### `ssp-core::catalogue`: what can be backtested (A3; the matrices' instruments in B3)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `catalogue/build.rs` | 245 | 99.50% (200/201; 1 missed) | `core/catalogue/build.rs` 5 |
| `catalogue/matrix.rs` | 236 | 97.08% (166/171; 5 missed) | `core/catalogue/matrix.rs` 5 |
| `catalogue/mod.rs` | 4 | no executable lines | through module/integration tests |
| `catalogue/object.rs` | 71 | 100.00% (12/12; 0 missed) | through module/integration tests |
| `catalogue/reasons.rs` | 109 | 100.00% (91/91; 0 missed) | through module/integration tests |

- **Does:** http-api §8's object for the index chains and India VIX, with its seven reasons, from the archive's listing, the registry, the classifier and the admin rows. **Since B3** (`matrix.rs`) a matrix source's instrument counts the registered days whose day record lists one of its ids: an index lists its `INDICES_FnO` spot (`canonical` false) and futures, an index only `INDICES_FnO` holds is listed with those two alone, and every stock follows the indices, NSE's, with its futures and its equity leg. Futures give `no_days`, `no_lot_size` (the earliest contract listed on the range's days with no `index_future` or `stock_future` row), `no_charge_rate` and `no_session` (`fo`); equity `no_days`, `no_charge_rate` (`equity_intraday`) and `no_session` (`cm`). The reasons are written once, in `reasons.rs`.
- **Open:** B10's `GET /api/feed/v1/underlyings` does not read it yet. Not run: the options' charges check with no date to make it on (`build.rs` line 203); in `matrix.rs`, futures of an index this release has no row for (lines 145 and 151, which a later release's registry could hold) and the no-date arms (156, 188).

### `ssp-core::access`: the Access JWT check (A6, the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `access/keys.rs` | 87 | 100.00% (46/46; 0 missed) | `core/access/keys.rs` 8 |
| `access/mod.rs` | 6 | no executable lines | no direct tests |
| `access/token.rs` | 140 | 88.73% (63/71; 8 missed) | `core/access/token.rs` 17 |

- **Does:** the Cloudflare Access check of [accounts-and-access](completed/accounts/accounts-and-access.md) §2. `jsonwebtoken` (with `aws_lc_rs`) checks only the RS256 signature against the team's key set; this module's own code checks the audience (a string or a list), the issuer, `exp`, `nbf` and `iat` with 60 s of leeway, refuses `alg: none` and every other malformed token as `malformed`, and lower-cases the email. The key set is fetched over rustls (`reqwest` 0.13.5), and fetched again for an unknown key id at most once a minute, after a failed fetch too.
- **Read by:** `ssp-app`'s gate, on every request but `/health` (A6). The feed's service tokens are B10's.
- **Weakest file:** `token.rs`: the names `AccessError::kind` gives seven of its refusals (lines 42 to 49) and one branch of a malformed header (line 134) are never run.

### `ssp-core::results`: a run's and a view's files (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `results/daily.rs` | 269 | 96.72% (177/183; 6 missed) | `core/results/daily.rs` 3 |
| `results/equity.rs` | 104 | 100.00% (66/66; 0 missed) | `core/results/equity.rs` 4 |
| `results/events.rs` | 68 | 100.00% (41/41; 0 missed) | `core/results/events.rs` 1 |
| `results/fills.rs` | 329 | 100.00% (202/202; 0 missed) | `core/results/fills.rs` 5 |
| `results/folder.rs` | 44 | 100.00% (25/25; 0 missed) | `core/results/folder.rs` 3 |
| `results/json.rs` | 35 | 94.74% (18/19; 1 missed) | `core/results/json.rs` 3 |
| `results/mod.rs` | 37 | no executable lines | through module/integration tests |
| `results/settings.rs` | 161 | 100.00% (69/69; 0 missed) | `core/results/settings.rs` 4 |
| `results/table.rs` | 255 | 100.00% (185/185; 0 missed) | `core/results/table.rs` 7 |
| `results/trades.rs` | 251 | 96.70% (176/182; 6 missed) | `core/results/trades.rs` 3 |
| `results/view.rs` | 127 | 100.00% (54/54; 0 missed) | `core/results/view.rs` 3 |

- **Does:** the run's files of [data-model](plans/next/data-model.md) §3 and a view's of [analytics-worker](engine/completed/analytics/analytics-worker.md) §3, in Parquet (ZSTD) and JSON. Each carries `ssp_schema` 1 and is refused without it, with another version or with other columns. Unknown values are null, never 0; nano-paise are `decimal(38,0)`; the same rows give byte-identical files. A run is written under `.<name>.partial` and renamed when complete, never over a finished folder or into a leftover partial one. The equity curve keeps each minute's last second, every fill second and each day's first and last.
- **Weakest files:** `trades.rs` (5 of its 20 functions never run), `daily.rs` (4 of 22) and `json.rs` (7 of its 43 regions).
- **Open:**
  - `PartialFolder` is read only by tests until A6's builder runner makes a run's folder; `backtest::run` writes into the one it is given.
  - The pyarrow round trip of these files is B6's (the `product` track's).

### `ssp-core::metrics`: the thin slice's metrics (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `metrics/days.rs` | 69 | 100.00% (49/49; 0 missed) | `core/metrics/days.rs` 4 |
| `metrics/drawdown.rs` | 102 | 100.00% (79/79; 0 missed) | `core/metrics/drawdown.rs` 5 |
| `metrics/mod.rs` | 8 | no executable lines | through module/integration tests |
| `metrics/report.rs` | 94 | 100.00% (41/41; 0 missed) | `core/metrics/report.rs` 4 |
| `metrics/trades.rs` | 41 | 100.00% (27/27; 0 missed) | `core/metrics/trades.rs` 3 |
| `metrics/value.rs` | 89 | 100.00% (30/30; 0 missed) | `core/metrics/value.rs` 3 |

- **Does:** the 17 keys of [analytics-plan](engine/next/analytics-plan.md) §2's thin slice from a view's days and trades, in paise, each with its sample size and unknown when a day or trade it rests on is unknown; the deepest drawdown episode, `censored` when not recovered; the result's four labels.
- **Open:** the rest of the metric table is B7's.

### `ssp-core::spec`: the strategy document and its interpreter (A5; its parsing built in the `engine` track's A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `spec/carry.rs` | 138 | 98.15% (106/108; 2 missed) | through module/integration tests |
| `spec/decimal.rs` | 66 | 100.00% (48/48; 0 missed) | `core/spec/decimal.rs` 4 |
| `spec/document.rs` | 361 | 100.00% (44/44; 0 missed) | `core/spec/document.rs` 1 |
| `spec/entries.rs` | 280 | 94.61% (228/241; 13 missed) | through module/integration tests |
| `spec/holding.rs` | 239 | 94.00% (188/200; 12 missed) | through module/integration tests |
| `spec/issue.rs` | 112 | 100.00% (55/55; 0 missed) | `core/spec/issue.rs` 2 |
| `spec/json.rs` | 284 | 93.43% (199/213; 14 missed) | `core/spec/json.rs` 6 |
| `spec/levels.rs` | 81 | 100.00% (56/56; 0 missed) | `core/spec/levels.rs` 5 |
| `spec/mod.rs` | 26 | no executable lines | through module/integration tests |
| `spec/params.rs` | 129 | 98.13% (105/107; 2 missed) | `core/spec/params.rs` 4 |
| `spec/read.rs` | 308 | 93.15% (204/219; 15 missed) | `core/spec/read.rs` 5 |
| `spec/read_document.rs` | 305 | 96.67% (203/210; 7 missed) | `core/spec/holding.rs` 8, `core/spec/read_document.rs` 8 |
| `spec/read_filters.rs` | 173 | 94.70% (125/132; 7 missed) | `core/spec/read_filters.rs` 4 |
| `spec/read_legs.rs` | 337 | 94.87% (222/234; 12 missed) | `core/spec/instruments.rs` 10, `core/spec/read_legs.rs` 4 |
| `spec/read_params.rs` | 102 | 91.76% (78/85; 7 missed) | through module/integration tests |
| `spec/resolve.rs` | 144 | 99.04% (103/104; 1 missed) | `core/spec/resolve.rs` 2 |
| `spec/risk.rs` | 114 | 90.80% (79/87; 8 missed) | through module/integration tests |
| `spec/schema.rs` | 138 | 97.00% (97/100; 3 missed) | `core/spec/schema.rs` 4 |
| `spec/series.rs` | 170 | 100.00% (91/91; 0 missed) | `core/spec/series.rs` 4 |
| `spec/strategy.rs` | 219 | 99.22% (128/129; 1 missed) | through module/integration tests |
| `spec/strike.rs` | 84 | 89.29% (50/56; 6 missed) | `core/spec/strike.rs` 3 |
| `spec/underlying.rs` | 80 | 100.00% (60/60; 0 missed) | `core/spec/underlying.rs` 3 |
| `spec/validate.rs` | 188 | 97.42% (151/155; 4 missed) | `core/spec/validate.rs` 10 |
| `spec/values.rs` | 157 | 98.73% (78/79; 1 missed) | `core/spec/values.rs` 3 |

- **Does:** reads the document from its text, keeping each number's decimal text; refuses unknown fields; resolves parameters; reports [strategy-spec](engine/next/strategy-spec.md) §9's codes, `E_UNDERLYING` and `W_NOT_BACKTESTABLE` against a catalogue among them (`underlying`); gives the JSON Schema of `GET /strategies/schema` and the series and columns a document reads. **The interpreter** (`strategy`, `entries`, `risk`, `strike`, `levels`) runs spec §1's steps 3 to 7 for example A's features and a leg's simple momentum, at each captured second `backtest` steps it on. Only those features are typed; every other documented key is accepted only when null or empty.
- **Weakest files:** `risk.rs` (88.51%: a refused exit order and the overall stop's unset cases), `strike.rs` (90.91%: the names of four unresolved reasons) and `read_params.rs` (91.76% of lines, 85.35% of regions).
- **Open:** the strategy save and validate routes do not yet call `check_underlying` (A6's). Everything else of the builder is B4's and B5's.

### `ssp-core::costs`: charges, brokerage and lot sizes (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `costs/brokerage.rs` | 60 | 96.97% (32/33; 1 missed) | `core/costs/brokerage.rs` 2 |
| `costs/charges.rs` | 306 | 99.53% (213/214; 1 missed) | `core/costs/charges.rs` 11 |
| `costs/day.rs` | 58 | 100.00% (34/34; 0 missed) | `core/costs/day.rs` 3 |
| `costs/lots.rs` | 26 | 100.00% (12/12; 0 missed) | `core/costs/lots.rs` 2 |
| `costs/mod.rs` | 8 | no executable lines | through module/integration tests |
| `costs/units.rs` | 11 | 100.00% (3/3; 0 missed) | `core/costs/units.rs` 1 |

- **Does:** each charge component exact from the `tables` rows of the underlying's exchange, in 10^-18 paise (GST in 10^-27); a fill's parts rounded up to the nano-paisa and a day's charges up to the paisa per exchange segment; brokerage plans, the plan's row kept apart from the charge rows (A5); lot sizes by the contract's expiry.
- **Evidence:** [the costs reference](plans/reference/indian-market-costs-and-contracts.md) §9 by hand: example A ₹62.0251 unrounded and ₹62.03 for the day, example B ₹966.2155 and ₹966.22; a SENSEX sale charged from BSE's rows with no IPFT, a NIFTY one from NSE's.
- **Open:** settlement and the exercise STT are B4's.

### `ssp-core::sim`: fills, positions and P&L (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `sim/book.rs` | 357 | 99.67% (299/300; 1 missed) | `core/sim/book.rs` 12 |
| `sim/carry.rs` | 163 | 99.29% (139/140; 1 missed) | through module/integration tests |
| `sim/close.rs` | 132 | 99.07% (106/107; 1 missed) | through module/integration tests |
| `sim/day.rs` | 58 | 100.00% (18/18; 0 missed) | through module/integration tests |
| `sim/fill.rs` | 31 | 100.00% (14/14; 0 missed) | `core/sim/fill.rs` 5 |
| `sim/intent.rs` | 87 | 100.00% (52/52; 0 missed) | `core/sim/intent.rs` 6 |
| `sim/mod.rs` | 13 | no executable lines | through module/integration tests |
| `sim/order.rs` | 109 | 89.19% (33/37; 4 missed) | `core/sim/order.rs` 2 |
| `sim/quote.rs` | 198 | 98.13% (105/107; 2 missed) | `core/sim/quote.rs` 3, `core/sim/quote_matrix.rs` 5 |
| `sim/record.rs` | 201 | 100.00% (159/159; 0 missed) | `core/sim/record.rs` 3 |
| `sim/settle.rs` | 297 | 94.83% (220/232; 12 missed) | `core/sim/settle.rs` 11 |

- **Does:** market orders on index options, filled at the touch of the next captured second after the decision and never at it; slippage against the decision second's LTP, its bid and ask kept; one pending order per leg; positions, square-off, the excursions marked each second, the close's rules and P&L in paise. Prices come through `view` behind a `Quotes` trait.
- **Weakest file:** `order.rs` (90.62% of lines, 88.00% of regions).
- **Open:** limit and stop orders and the other fill models are B4's.

### `ssp-core::adjust`: a view of a finished run (A4)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `adjust/filters.rs` | 98 | 100.00% (70/70; 0 missed) | `core/adjust/filters.rs` 4 |
| `adjust/mod.rs` | 6 | no executable lines | through module/integration tests |
| `adjust/slippage.rs` | 112 | 100.00% (81/81; 0 missed) | `core/adjust/slippage.rs` 5 |
| `adjust/view.rs` | 273 | 99.12% (226/228; 2 missed) | `core/adjust/view.rs` 6 |

- **Does:** applies a view's filters (excluded dates, DTE, weekdays, VIX, regimes) and its slippage percentage (every fill, entries only or exits only) to a run's stored fills, trades and days, recomputing each kept fill's charges at its booked price; the base view comes from the document's own filters and percentage. A day's filters are judged from its `DayKeys`, the rule the interpreter's in-run filters use too (A5).
- **Evidence:** a day read at 0% and at 5% keeps its fills, exits and stop levels, and at 5% its percentage is 74,263 paise; every kept day and trade satisfies the decomposition identity; over seven fixture days and three filter sets, the filters after the run give the same day statuses, kept fills and metrics as inside it (A5's class test).
- **Open:** the adjustment routes are A6's.

### `ssp-core::backtest`: the run's one entry point (A5)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `backtest/carry.rs` | 76 | 73.91% (34/46; 12 missed) | through module/integration tests |
| `backtest/day.rs` | 297 | 98.41% (186/189; 3 missed) | `core/backtest/day.rs` 4, `core/backtest/expiry.rs` 3 |
| `backtest/days.rs` | 250 | 89.36% (168/188; 20 missed) | through module/integration tests |
| `backtest/finish.rs` | 150 | 100.00% (136/136; 0 missed) | through module/integration tests |
| `backtest/input.rs` | 180 | 80.43% (37/46; 9 missed) | through module/integration tests |
| `backtest/mod.rs` | 39 | no executable lines | `core/backtest/entry.rs` 4, `core/backtest/example_a.rs` 4, `core/backtest/filters.rs` 4, `core/backtest/holds.rs` 10, `core/backtest/holds/gaps.rs` 6, `core/backtest/holds/risk.rs` 6, `core/backtest/holds/settlement.rs` 3, `core/backtest/legs.rs` 3, `core/backtest/models.rs` 2, `core/backtest/resolution.rs` 3 |
| `backtest/record.rs` | 35 | no executable lines | through module/integration tests |
| `backtest/run.rs` | 199 | 95.71% (156/163; 7 missed) | `core/backtest/instrument_refusal.rs` 2, `core/backtest/run.rs` 8 |
| `backtest/session.rs` | 129 | 80.43% (74/92; 18 missed) | through module/integration tests |
| `backtest/state.rs` | 19 | no executable lines | through module/integration tests |
| `backtest/vix.rs` | 71 | 100.00% (43/43; 0 missed) | through module/integration tests |
| `backtest/write.rs` | 36 | 100.00% (20/20; 0 missed) | through module/integration tests |

- **Entry point:** `ssp_core::backtest::run(input, progress, stop)` ([simulator](engine/next/simulator.md) §1 and its "As built"): the document checked against the run and the catalogue built for its range, the range's trading dates walked with `clock`, `view`, the interpreter, `sim` and `costs`, and the run's files, `run.json` and the base view written with `results`, `adjust` and `metrics`. It reads `Clock`, `View`, `IndexDay::error`, `lots::lot_size`, `Sim` and `DayTotals`, which earlier records listed as read only by tests.
- **Over its fixtures:** example A's ten fills over `tests/fixtures/examples/` (seven NIFTY days written through tickvault's `IndexBinWriter` at `5f62a2f`), each to the paisa as worked out by hand; under the base view's 0.5% its two days net −₹10,644.47. One document over NIFTY, BANKNIFTY and SENSEX is charged ₹7,567.34, ₹7,781.52 and ₹7,542.12 (NSE, NSE, BSE), with SENSEX's ATM call and put ids 253 and 254.
- **Weakest files:** `input.rs` (its errors' messages and `FillModel::from_name`, which the `product` track's run rows will read) and `session.rs` (a stock or unclassified underlying, and a day with no session in force, which the catalogue refuses first).
- **Open:** the `product` track's builder runner (A6) and `ssp-app check run` (A7) do not yet call it; the events cap `SSP_MAX_EVENTS_PER_RUN` has no reader.

### `ssp-app`: the service and its headless runners (A0 to A3; `check register`'s admin rows, market table and catalogue in B3; `check run` in A7)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `admin_rows.rs` | 227 | 97.62% (123/126; 3 missed) | `app/admin_rows.rs` 3 |
| `check.rs` | 66 | 82.50% (33/40; 7 missed) | through module/integration tests |
| `check_run.rs` | 374 | 91.53% (270/295; 25 missed) | through module/integration tests |
| `check_run_report.rs` | 103 | 30.30% (10/33; 23 missed) | through module/integration tests |
| `cli.rs` | 281 | 99.33% (148/149; 1 missed) | `app/cli.rs` 13, `app/cli_run.rs` 4 |
| `config.rs` | 266 | 100.00% (162/162; 0 missed) | `app/config.rs` 22, `app/config/audit.rs` 4 |
| `config/resources.rs` | 25 | 100.00% (13/13; 0 missed) | through module/integration tests |
| `db.rs` | 47 | 100.00% (19/19; 0 missed) | through module/integration tests |
| `http.rs` | 223 | 99.29% (139/140; 1 missed) | `app/http.rs` 10, `app/http/error.rs` 5, `app/http/filters.rs` 4 |
| `lib.rs` | 234 | 94.34% (150/159; 9 missed) | through module/integration tests |
| `main.rs` | 74 | 98.28% (57/58; 1 missed) | through module/integration tests |
| `register.rs` | 328 | 94.32% (249/264; 15 missed) | `app/register.rs` 3 |
| `register_report.rs` | 194 | 96.43% (54/56; 2 missed) | through module/integration tests |

- **Entry points:** serving on 47450 with `GET /health`; `ssp-app check decode` (index chains, and from B1 the stock and index F&O matrices) and `ssp-app check register` (from B3 every source of the archive, each source-day reported with its `source`, and the catalogue in its report), with the flags `--archive`, `--registry`, `--underlying` (any index folder's name, capital letters and digits, 1 to 31 bytes), `--from`, `--to`, and from B3 `--admin` (the admin rows file, a JSON object of tables by name, each row its columns by name) and `--data` (which needs `--admin`: the market row of every registered index day whose file has none, through the `registry_check` job's own `days_without_a_row` and `write`).
- **Weakest files (the `check` runners):** `check.rs`: a decode error other than a missing folder, a report that cannot be written, an unmeasured rate, and one argument of the summary line; `register.rs`: a failed registration, log read, market or catalogue step, or report write, and two arguments of the summary line; `register_report.rs`: an archive that cannot be listed, in two closures; `admin_rows.rs`: a charge row that names no instrument kind or component (lines 210 and 215). The summary lines' arguments are marked unrun although tests check those lines.
- **`check run`** (A7, the `product` track's): `ssp-app check run --archive --registry --admin --strategy --from --to --out [--adjustment]` runs a builder document through `backtest::run` with no database, over the registry folder `check register` left (read, never written) and the same admin rows file (it reads `market_sessions`, `lot_sizes` and `charge_rates`), per second, `next_touch`, with no capital, plan or untrusted day; it writes the run under `<out>/run/` and reports on stdout the days run, traded and left out, the base view's metrics, one adjustment's (settings as `run_adjustments` stores them), the rows used, the largest open day's heap bytes (each run day opened again after the run) and `VmHWM`. Its test runs example A through the `builder_run` job and through the binary with the admin tables dumped from that database by the manual's query: the base metrics, days, `left_out`, rows and the adjustment's metrics are equal.
- **Weakest files (`check run`):** `check_run_report.rs` (30.30%): every refusal but `not_backtestable` (`invalid`, `unsupported`, `catalogue_range`, `over_budget`, `archive`, `results`, `stopped`) is mapped by no test; `check_run.rs` (91.53%): an archive with no `INDICES/`, a run folder that cannot be made or finished, a day that cannot be opened again, a report that cannot be written, and parts of the summary line.
- **The schema:** `migrations/0001_init.sql` (every table) and `0002_seed_costs.sql` (sessions, index lots and charges, all unverified). They are migrated at start and tested by the integration tests above.

### `ssp-app`: accounts, jobs, runs and results (A6, the `product` track's)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `admin.rs` | 15 | no executable lines | through module/integration tests |
| `admin/audit.rs` | 77 | 100.00% (53/53; 0 missed) | through module/integration tests |
| `admin/charges.rs` | 223 | 98.85% (172/174; 2 missed) | through module/integration tests |
| `admin/console.rs` | 199 | 93.38% (141/151; 10 missed) | through module/integration tests |
| `admin/costs.rs` | 71 | 96.43% (54/56; 2 missed) | through module/integration tests |
| `admin/events.rs` | 130 | 100.00% (103/103; 0 missed) | `app/admin/events.rs` 3 |
| `admin/jobs.rs` | 127 | 100.00% (94/94; 0 missed) | through module/integration tests |
| `admin/lot_import.rs` | 90 | 97.14% (68/70; 2 missed) | through module/integration tests |
| `admin/lots.rs` | 172 | 98.59% (140/142; 2 missed) | through module/integration tests |
| `admin/mktlots.rs` | 231 | 96.77% (180/186; 6 missed) | `app/admin/mktlots.rs` 9 |
| `admin/percent.rs` | 55 | 100.00% (36/36; 0 missed) | `app/admin/percent.rs` 4 |
| `admin/plans.rs` | 202 | 94.01% (157/167; 10 missed) | through module/integration tests |
| `admin/rates.rs` | 308 | 98.82% (252/255; 3 missed) | through module/integration tests |
| `admin/sessions.rs` | 219 | 98.36% (180/183; 3 missed) | through module/integration tests |
| `admin/settings.rs` | 152 | 100.00% (134/134; 0 missed) | `app/admin/settings.rs` 6 |
| `admin/users.rs` | 256 | 99.50% (201/202; 1 missed) | through module/integration tests |
| `audit_retention.rs` | 43 | 96.55% (28/29; 1 missed) | `app/audit_retention.rs` 1 |
| `auth.rs` | 8 | no executable lines | through module/integration tests |
| `auth/cookie.rs` | 31 | 100.00% (22/22; 0 missed) | `app/auth/cookie.rs` 3 |
| `auth/gate.rs` | 111 | 95.00% (57/60; 3 missed) | through module/integration tests |
| `auth/login.rs` | 268 | 100.00% (212/212; 0 missed) | `app/auth/login.rs` 3 |
| `auth/password.rs` | 86 | 98.11% (52/53; 1 missed) | `app/auth/password.rs` 8 |
| `auth/rules.rs` | 28 | 100.00% (22/22; 0 missed) | `app/auth/rules.rs` 2 |
| `auth/seed.rs` | 80 | 98.44% (63/64; 1 missed) | through module/integration tests |
| `auth/session.rs` | 166 | 98.11% (104/106; 2 missed) | through module/integration tests |
| `auth/token.rs` | 23 | 100.00% (14/14; 0 missed) | through module/integration tests |
| `catalogue.rs` | 96 | 98.15% (53/54; 1 missed) | through module/integration tests |
| `clock.rs` | 14 | 100.00% (3/3; 0 missed) | through module/integration tests |
| `db/adjustments.rs` | 95 | 96.55% (56/58; 2 missed) | through module/integration tests |
| `db/admin_rows.rs` | 273 | 95.59% (195/204; 9 missed) | through module/integration tests |
| `db/attempts.rs` | 66 | 100.00% (49/49; 0 missed) | through module/integration tests |
| `db/audit.rs` | 97 | 100.00% (62/62; 0 missed) | through module/integration tests |
| `db/caller.rs` | 142 | 100.00% (110/110; 0 missed) | through module/integration tests |
| `db/cost_rows.rs` | 321 | 99.53% (213/214; 1 missed) | through module/integration tests |
| `db/feed_role.rs` | 193 | 100.00% (122/122; 0 missed) | `app/db/feed_role.rs` 3 |
| `db/jobs.rs` | 92 | 100.00% (63/63; 0 missed) | through module/integration tests |
| `db/key_page.rs` | 66 | 100.00% (49/49; 0 missed) | through module/integration tests |
| `db/lot_import.rs` | 65 | 100.00% (52/52; 0 missed) | through module/integration tests |
| `db/market_events.rs` | 89 | 98.31% (58/59; 1 missed) | through module/integration tests |
| `db/page.rs` | 118 | 100.00% (56/56; 0 missed) | `app/db/page.rs` 4 |
| `db/runs.rs` | 328 | 98.81% (250/253; 3 missed) | through module/integration tests |
| `db/sessions.rs` | 95 | 100.00% (68/68; 0 missed) | through module/integration tests |
| `db/settings.rs` | 133 | 100.00% (90/90; 0 missed) | through module/integration tests |
| `db/shares.rs` | 160 | 97.35% (110/113; 3 missed) | through module/integration tests |
| `db/strategies.rs` | 263 | 97.38% (186/191; 5 missed) | through module/integration tests |
| `db/strategies/copies.rs` | 111 | 100.00% (78/78; 0 missed) | through module/integration tests |
| `db/tables.rs` | 270 | 94.76% (181/191; 10 missed) | through module/integration tests |
| `db/trials.rs` | 52 | 100.00% (46/46; 0 missed) | through module/integration tests |
| `db/usage.rs` | 31 | 100.00% (16/16; 0 missed) | through module/integration tests |
| `db/users.rs` | 194 | 100.00% (146/146; 0 missed) | through module/integration tests |
| `http/adjustments.rs` | 329 | 88.62% (257/290; 33 missed) | through module/integration tests |
| `http/copies.rs` | 57 | 100.00% (37/37; 0 missed) | through module/integration tests |
| `http/error.rs` | 204 | 100.00% (114/114; 0 missed) | `app/http/error.rs` 5 |
| `http/extract.rs` | 55 | 100.00% (27/27; 0 missed) | through module/integration tests |
| `http/filters.rs` | 315 | 97.92% (188/192; 4 missed) | `app/http/filters.rs` 4 |
| `http/jobs.rs` | 148 | 96.12% (99/103; 4 missed) | through module/integration tests |
| `http/limits.rs` | 124 | 100.00% (75/75; 0 missed) | through module/integration tests |
| `http/market.rs` | 53 | 100.00% (37/37; 0 missed) | through module/integration tests |
| `http/results.rs` | 338 | 97.33% (292/300; 8 missed) | through module/integration tests |
| `http/rows.rs` | 151 | 99.26% (135/136; 1 missed) | through module/integration tests |
| `http/runs.rs` | 358 | 98.61% (284/288; 4 missed) | through module/integration tests |
| `http/shares.rs` | 104 | 98.48% (65/66; 1 missed) | through module/integration tests |
| `http/strategies.rs` | 308 | 98.79% (244/247; 3 missed) | through module/integration tests |
| `jobs.rs` | 8 | no executable lines | through module/integration tests |
| `jobs/analysis.rs` | 78 | 98.51% (66/67; 1 missed) | through module/integration tests |
| `jobs/builder.rs` | 347 | 95.99% (263/274; 11 missed) | through module/integration tests |
| `jobs/charged.rs` | 201 | 94.74% (126/133; 7 missed) | `app/jobs/charged.rs` 1 |
| `jobs/hold.rs` | 64 | 100.00% (41/41; 0 missed) | `app/jobs/hold.rs` 6 |
| `jobs/market.rs` | 165 | 95.73% (112/117; 5 missed) | `app/jobs/market.rs` 3 |
| `jobs/queue.rs` | 399 | 99.03% (307/310; 3 missed) | `app/jobs/queue.rs` 2 |
| `jobs/registry.rs` | 149 | 76.67% (92/120; 28 missed) | through module/integration tests |
| `jobs/runner.rs` | 311 | 87.86% (181/206; 25 missed) | through module/integration tests |

The integration tests of these files (`tests/integration/app/`, 121): `access.rs` 5, `adjustments.rs` 2, `admin_forms.rs` 6, `admin_users.rs` 6, `builder.rs` 6, `console.rs` 5, `feed_role.rs` 3, `hold.rs` 9, `isolation.rs` 5, `jobs.rs` 6, `lapsed.rs` 2, `login.rs` 6, `market_days.rs` 4, `open.rs` 1, `queue.rs` 12, `results.rs` 4, `runs.rs` 7, `runs_reads.rs` 3, `secrets.rs` 1, `seed.rs` 4, `sessions.rs` 9, `strategies.rs` 8, `teardown.rs` 1, `underlyings.rs` 5 and `worker_files.rs` 1. `worker_files.rs` writes the worker's fixtures with `ssp-core`'s writers and fails when the committed bytes under `tests/python/fixtures/results/` differ. `teardown.rs` tests the test support: a test that fails before its own drop still drops its database.

- **Does:**
  - **Accounts** ([accounts-and-access](completed/accounts/accounts-and-access.md)): every request but `/health` needs the Access JWT (`ssp-core::access`), or, with `SSP_REQUIRE_ACCESS=false` on a loopback address only, the development sign-in as `SSP_DEV_ACCESS_EMAIL`; then the app's own session, bound to the account's email. Passwords are Argon2id (m=19456, t=2, p=1). A session is a 32-byte cookie stored as its SHA-256, with a CSRF token on every write. Failed sign-ins lock a username and an address. The admin is seeded at the first start from `SSP_ADMIN_USERNAME`, `SSP_ADMIN_PASSWORD` and `SSP_ADMIN_EMAIL`, and creates every other account with a one-time password.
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
| `config.rs` | 43 | 100.00% (25/25; 0 missed) | `feed/config.rs` 4 |
| `http.rs` | 28 | 100.00% (12/12; 0 missed) | `feed/http.rs` 2 |
| `lib.rs` | 28 | 89.47% (17/19; 2 missed) | through module/integration tests |
| `main.rs` | 28 | 96.30% (26/27; 1 missed) | through module/integration tests |

- **Entry point:** serving on 47451 with `GET /health`. Nothing else is built (B10).

### `python/ssp_worker`: the analytics worker (A0 scaffold, B6, the `product` track's)

| File | Lines | Statements covered | Collected test cases |
| --- | --- | --- | --- |
| `__init__.py` | 0 | no executable statements | through worker tests |
| `__main__.py` | 111 | 87.88% (58/66; 8 missed) | `test_main.py` 11 |
| `analyses/__init__.py` | 7 | 100.00% (5/5; 0 missed) | through worker tests |
| `analyses/base.py` | 28 | 100.00% (21/21; 0 missed) | through worker tests |
| `analyses/permutation.py` | 70 | 95.12% (39/41; 2 missed) | `analyses/test_permutation.py` 8 |
| `child.py` | 159 | 72.55% (74/102; 28 missed) | `test_child.py` 8, `test_child_audit.py` 1, `test_limits.py` 7 |
| `figures/__init__.py` | 0 | no executable statements | through worker tests |
| `figures/distribution.py` | 32 | 100.00% (12/12; 0 missed) | through worker tests |
| `inputs.py` | 175 | 100.00% (75/75; 0 missed) | `test_inputs.py` 21 |
| `jobs.py` | 136 | 98.51% (66/67; 1 missed) | `test_jobs.py` 9 |
| `market_hours.py` | 64 | 100.00% (47/47; 0 missed) | `test_market_hours.py` 9 |
| `report.py` | 118 | 92.86% (65/70; 5 missed) | through worker tests |
| `series.py` | 16 | 100.00% (6/6; 0 missed) | `test_series.py` 2 |
| `supervisor.py` | 318 | 89.05% (187/210; 23 missed) | `test_supervisor.py` 15, `test_hold.py` 3, `test_limits.py` 7 |

- **Does:** [analytics-worker](engine/completed/analytics/analytics-worker.md) §4 to §6 for a run's view. `python -m ssp_worker` claims `analysis` jobs only, under `ssp-app`'s claim lock and `max_analysis_jobs` (seeded from `SSP_MAX_ANALYSIS_JOBS`), leases them for 60 s and renews them every 20 s, wakes on `LISTEN ssp_jobs` or its 1 s tick, and claims nothing while either exchange's session in force is open; a child running at the open is stopped and its job queued as `requeued_at_open`. For each job it clears what an earlier attempt left beside `view/`, writes `job.json` and starts `python -I -m ssp_worker.child` in a fresh environment. The child sets its limits from `job.json` once its libraries are loaded (RLIMIT_AS, RLIMIT_CPU, RLIMIT_NOFILE 256, RLIMIT_FSIZE 2 GiB, RLIMIT_CORE 0), reads only `job.json` and its view, runs each analysis in its own `try`, and writes `report.json`, `tables/`, `figures/` and `manifest.json`. The supervisor checks them, kills a child past its wall clock, names each limit in the job's error, and mirrors the job into its `analyses` row. The one analysis is the sign-flip permutation test of the mean daily net P&L (SciPy's, exact when the 2^n flips fit in 9,999 reps), with its null distribution's quantiles and a Plotly figure.
- **Evidence:** over the engine's example days and example A, a run and an adjustment each gave one analysis, done by the worker, and the base view analysed again gave byte-identical `report.json`, table and figure (the engine's build log, B6).
- **Weakest file:** `child.py` (73%): its `main`, the limits and the exits run only in the child's own process, which the tests start but coverage does not follow.
- **Open:** the market table and the ledger as inputs, sweeps' and walk-forwards' analyses, a user's request and the rest of §7's analyses and figures (B7); the dashboard drawing the figures (B8).

### `ui/`: the dashboard (the A0 scaffold, the admin's plain forms in A6, A7's pages)

| File | Lines | Lines covered |
| --- | --- | --- |
| `api/client.ts` | 58 | 100.00% (23/23; 0 missed) |
| `api/queries/admin.ts` | 36 | 100.00% (15/15; 0 missed) |
| `api/queries/health.ts` | 10 | 100.00% (2/2; 0 missed) |
| `api/queries/results.ts` | 97 | 100.00% (28/28; 0 missed) |
| `api/queries/runs.ts` | 59 | 100.00% (22/22; 0 missed) |
| `api/queries/session.ts` | 60 | 100.00% (20/20; 0 missed) |
| `api/queries/strategies.ts` | 50 | 100.00% (14/14; 0 missed) |
| `api/types.ts` | 311 | no executable lines |
| `builder/BuilderForm.tsx` | 189 | 90.62% (29/32; 3 missed) |
| `builder/LegRows.tsx` | 102 | 100.00% (26/26; 0 missed) |
| `builder/UnderlyingPicker.tsx` | 71 | 94.73% (18/19; 1 missed) |
| `builder/draft.ts` | 265 | 100.00% (59/59; 0 missed) |
| `builder/fields.tsx` | 117 | 100.00% (11/11; 0 missed) |
| `format/rupees.ts` | 26 | 100.00% (16/16; 0 missed) |
| `format/time.ts` | 7 | 100.00% (3/3; 0 missed) |
| `main.tsx` | 29 | not instrumented (CSS/entry point) |
| `pages/admin/AdminCostsPage.tsx` | 115 | 100.00% (13/13; 0 missed) |
| `pages/admin/AdminHolidaysPage.tsx` | 86 | 100.00% (10/10; 0 missed) |
| `pages/admin/AdminRatesPage.tsx` | 103 | 100.00% (15/15; 0 missed) |
| `pages/admin/AdminUsersPage.tsx` | 70 | 100.00% (8/8; 0 missed) |
| `pages/admin/Problems.tsx` | 32 | 100.00% (9/9; 0 missed) |
| `pages/admin/RateReminder.tsx` | 22 | 100.00% (10/10; 0 missed) |
| `pages/home/HomePage.tsx` | 19 | 100.00% (6/6; 0 missed) |
| `pages/jobs/JobsPage.tsx` | 100 | 100.00% (22/22; 0 missed) |
| `pages/login/ChangePasswordPage.tsx` | 52 | 100.00% (14/14; 0 missed) |
| `pages/login/LoginPage.tsx` | 53 | 100.00% (14/14; 0 missed) |
| `pages/runs/RunResultPage.tsx` | 88 | 95.23% (20/21; 1 missed) |
| `pages/runs/RunSetupPage.tsx` | 190 | 98.07% (51/52; 1 missed) |
| `pages/runs/baseView.ts` | 15 | 100.00% (5/5; 0 missed) |
| `pages/shell/AppShell.tsx` | 43 | 100.00% (7/7; 0 missed) |
| `pages/shell/MarketBanner.tsx` | 26 | 100.00% (10/10; 0 missed) |
| `pages/shell/RequireSession.tsx` | 21 | 90.00% (9/10; 1 missed) |
| `pages/strategies/StrategyEditorPage.tsx` | 74 | 100.00% (15/15; 0 missed) |
| `pages/strategies/StrategyListPage.tsx` | 43 | 100.00% (4/4; 0 missed) |
| `results/AdjustmentsPanel.tsx` | 160 | 100.00% (40/40; 0 missed) |
| `results/Charts.tsx` | 96 | 100.00% (39/39; 0 missed) |
| `results/Tiles.tsx` | 109 | 100.00% (44/44; 0 missed) |
| `results/TradeTable.tsx` | 85 | 100.00% (17/17; 0 missed) |
| `router.tsx` | 65 | 100.00% (15/15; 0 missed) |
| `styles/admin.module.css` | 46 | not instrumented (CSS/entry point) |
| `styles/builder.module.css` | 79 | not instrumented (CSS/entry point) |
| `styles/home.module.css` | 26 | not instrumented (CSS/entry point) |
| `styles/login.module.css` | 25 | not instrumented (CSS/entry point) |
| `styles/results.module.css` | 118 | not instrumented (CSS/entry point) |
| `styles/shell.module.css` | 44 | not instrumented (CSS/entry point) |
| `styles/tokens.css` | 45 | not instrumented (CSS/entry point) |

- **Sizes:** `ui/src/` holds 3,154 lines of TypeScript and 383 of CSS (`styles/`: `tokens.css` and a module per feature: `shell`, `home`, `login`, `admin`, `builder`, `results`). Test helpers: `tests/setup.ts`, `tests/pages/admin/serve.tsx`, `tests/support/routed.tsx` (the app's router over a stubbed `fetch`), `tests/builder/catalogue.ts`, `tests/results/fixtures.ts`.
- **Does** (A7, [dashboard](plans/next/dashboard.md) §2, §4 to §8): sign-in, with the Google email shown and a mismatched one named, and the first-password change; every other page behind the session; the market-hours banner from `GET /market/status`, every minute. The builder edits A5's document (the underlying, the entry at a time or within a range, the exit and no-re-entry times, the DTE filter by the chips 0 to 6 with further DTEs to 40 or every DTE, the weekday and VIX filters, the excluded dates, legs by ATM, ITM n, OTM n or an exact strike with stop-loss, target, `check_on`, re-entries at cost and momentum, the overall MTM stop, the slippage percentage), validates and saves it; its underlying picker lists the catalogue's underlyings in its order and disables each the builder cannot run, with the catalogue's reasons. Run setup reads the catalogue for the range typed and turns Start off with its reasons. The jobs list shows progress, a held job's start and a job requeued at the open, and links each run to its result. The results page names its view and shows the headline tiles with their sample sizes, a banner naming each unverified lot-size and charge row the run used, equity, underwater and daily P&L as SVG, and the trade list filtered by DTE and weekday; the adjustments panel posts data-model §2's settings and switches the page to the adjustment.
- **End to end:** `tests/e2e/smoke.spec.ts` (sign in, the health) and `tests/e2e/journey.spec.ts` (build-order A7's journey), against `ssp-app` over `tests/fixtures/examples`; `tests/e2e/serve.sh` makes the run's own database (`ssp_test_<32 hex>`) and data folder and drops them when Playwright stops it.
- **Weakest files:** `BuilderForm.tsx` (90.62%): the range entry's From and To fields and the underlying picker's change (lines 41, 42 and 180); `RequireSession.tsx` (90%): an answer of `auth/me` other than 401; `RunResultPage.tsx` (95.23%): a run that cannot be read. Branches are 89.43% in all; `TradeTable.tsx`'s 72.72% are its empty cells (a trade with no exit, no charges or no net).
- **Open** (not A7's, [the platform's build log](plans/build-log.md) A7): the Parameters section and the option chain panel, the run calendar, sharing, compare, sweeps, replays, analyses and their figures, and the admin pages B9 adds.

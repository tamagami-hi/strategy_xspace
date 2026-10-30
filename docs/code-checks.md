# Code checks

**The code as last verified, and the one place its checks are recorded.** Each verification of changed code replaces this page whole; nothing is appended, so it always holds the current results only. Its history is in `git log -p docs/code-checks.md` and the build logs. While the code fingerprint below is unchanged, this page *is* the verification: docs work, planning, reviews and gates cite it and re-run nothing ([RULES.md](../RULES.md), "The code-check record").

## The fingerprint

| | |
| --- | --- |
| **Code fingerprint** | `e2eb4ad` (2026-10-30 15:29 IST), the last commit that changed code. `d343946` (15:13) is the last that changed Rust or tests; `e2eb4ad` only added `.temp` to `.dockerignore`. |
| **Verified by** | GitHub CI run [41063916764](https://github.com/tamagami-hi/strategy_xspace/actions/runs/41063916764) on `66d75f0`, whose code is identical to `e2eb4ad`'s (`git diff --stat e2eb4ad 66d75f0` over the code paths is empty): 2026-10-30, 13:31 to 13:37 UTC, all 8 jobs green. |
| **Recorded** | 2026-10-30, from that run's log. Nothing was re-run locally: the code had not changed since CI ran. |
| **Stale when** | the command below prints anything other than `e2eb4ad`. Then re-check only the code that changed (`git diff --stat e2eb4ad..HEAD -- <the paths>`) and replace this page. |

```bash
git log -1 --format=%h -- crates python ui tests migrations docker config release_manager .github Cargo.toml Cargo.lock rust-toolchain.toml .dockerignore ':(exclude)*.md'
```

## The checks

| Check | Result |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --locked -- -D warnings` | pass, no warnings |
| `cargo audit` (dependency advisories) | pass |
| `cargo test --locked` | **265 passed**, 0 failed, 0 ignored |
| Rust coverage (`cargo llvm-cov`, at least 80% of lines) | **lines 97.80%** (2,862, 63 missed); regions 95.37% (4,512, 209 missed); functions 96.31% (406, 15 missed) |
| Python: `uv run --locked ruff check` | all checks passed |
| Python: `pytest` with coverage (at least 80%) | 7 passed; **85.29%** (34 statements, 5 missed) |
| Dashboard: `npm run typecheck` | pass |
| Dashboard: `npm audit --omit=dev --audit-level=high` | 0 vulnerabilities |
| Dashboard: Vitest with coverage (at least 80%) | 7 passed in 3 files; statements 100%, branches 94.73%, functions 100%, **lines 100%** |
| Dashboard: `npm run build` | JS 328.83 kB (104.93 kB gzip), CSS 1.54 kB |
| End to end (Playwright, against `ssp-app`) | 1 passed |
| Release scripts: `bash -n`, ShellCheck at error severity, the path contract, the two env examples' keys | pass |
| Images `app`, `feed`, `worker` | each builds, starts unconfigured printing its two lines, and runs as uid and gid 10001 |

## The test suites

| Suite | Where | Tests |
| --- | --- | --- |
| `ssp-core` unit | `tests/unit/core/`, included in `ssp_core`'s library | 197 |
| `ssp-app` unit | `tests/unit/app/` | 26 |
| `ssp-app` integration (needs Postgres) | `tests/integration/app/` | 33 |
| `ssp-feed` unit | `tests/unit/feed/` | 6 |
| `ssp-feed` integration | `tests/integration/feed/` | 3 |
| Python worker | `tests/python/ssp_worker/` | 7 |
| Dashboard (Vitest) | `ui/tests/` | 7, in 3 files |
| End to end (Playwright) | `ui/tests/e2e/smoke.spec.ts` | 1 |

## The modules

Lines are the file's length; "covered" is llvm-cov's line coverage from the run above; tests are the `#[test]` functions in the file's mirror under `tests/`.

Not in the tables:
- `ssp-core/src/lib.rs` and each `mod.rs` only declare modules and include the tests by `#[path]`, so llvm-cov reports no lines for them.
- `ssp-app/build.rs` reruns the build when `migrations/` changes.
- The test helpers `tests/unit/core/archive/support.rs`, `tests/unit/core/registry/support.rs` and `handmade.rs` hold no tests of their own.

### `ssp-core::archive`: reading tickvault's index chain files (A1; `chain::axes` in A2)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `archive/framing.rs` | 108 | 100% | `framing.rs` 8 |
| `archive/wire.rs` | 137 | 100% | `wire.rs` 8 |
| `archive/layout.rs` | 226 | 100% | `layout.rs` 10 |
| `archive/source.rs` | 30 | 100% | `source.rs` 5 |
| `archive/order.rs` | 39 | 100% | `order.rs` 6 |
| `archive/check.rs` | 279 | 100% | `check.rs` 9 |
| `archive/error.rs` | 105 | 93.33% | none of its own |
| `archive/chain/header.rs` | 119 | 100% | `chain/header.rs` 6 |
| `archive/chain/frame.rs` | 190 | 100% | `chain/frame.rs` 11 |
| `archive/chain/columns.rs` | 137 | 100% | `chain/columns.rs` 2 |
| `archive/chain/scan.rs` | 342 | 99.22% | `chain/scan.rs` 13 |
| `archive/chain/day.rs` | 130 | 98.94% | `chain/day.rs` 9 |
| `archive/chain/axes.rs` | 112 | 100% | `chain/axes.rs` 5 |

- **Does:** framing and streaming zstd; schemas 1 and 2; `.pN` segments merged by the one timestamp rule; malformed frames refused; schema-1 days `axis_untrusted`; a streaming axis reader that never holds a day.
- **Evidence:** all 386 files on `beonedge` decoded and matched tickvault's `scan_frames` ([a1-decode](market_data/reports/2026-10-30/a1-decode.md)).
- **Open for later milestones:**
  - `FrameRefusal::ALL` has no reader, and `FrameRef.sequence` is read only by tests (rule 15; A3's track, [parallel-build](plans/next/parallel-build.md) §6).
  - `ChainDay` holds a whole decompressed day (442 to 585 MB for NIFTY), so A3 needs the per-run memory budget of [simulator](engine/next/simulator.md) §2.

### `ssp-core::registry`: security ids for index chains (A2)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `registry/key.rs` | 307 | 100% | `key.rs` 8 |
| `registry/bytes.rs` | 132 | 100% | `bytes.rs` 7 |
| `registry/record.rs` | 253 | 100% | `record.rs` 13 |
| `registry/log.rs` | 126 | 100% | `log.rs` 9 |
| `registry/table.rs` | 131 | 100% | `table.rs` 9 |
| `registry/writer.rs` | 163 | 88.52% (regions 74.48%, functions 55.56%) | `writer.rs` 10 |
| `registry/register.rs` | 185 | 96.95% | `register.rs` 10 |
| `registry/rebuild.rs` | 166 | 97.58% | `rebuild.rs` 7 |
| `registry/summary.rs` | 67 | 97.30% | `summary.rs` 3 |
| `registry/error.rs` | 87 | 61.54% | none of its own |
| golden file | `tests/fixtures/registry/registry.v1.log` | | `golden.rs` 4 |

- **Does:** keys spelled as security-id-plan §2, dense ids from 1, `registry.v1.log` with CRC-32C records, the lock, torn tails truncated, bad records refused, registration in archive order, and the rebuild check.
- **Over the fixtures:** 245 ids on 5 source-days, and a 28,516-byte log that the rebuild reproduces.
- **Weakest files:**
  - `writer.rs`: 8 of its 18 functions and 49 of its 192 regions are never run.
  - `error.rs`: 10 of its 26 lines are never run.
- **Open:**
  - `Registration.indices_found` and `Opened.created` are read only by tests until A6.
  - The `beonedge` registration evidence is pending until tickvault is idle (market data build log, A2).

### `ssp-core::calendar`: days, expiries, DTE and market hours (A2)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `calendar/days.rs` | 85 | 100% | `days.rs` 12 |
| `calendar/market.rs` | 113 | 100% | `market.rs` 13 |

- **Open:** `MarketHours.date`, `MarketHours.trading_day`, `MarketState::Open`'s `closes` and `SessionRow.expiring_index_close` are read only by tests until A6's hold and `GET /api/v1/market/status`.

### `ssp-app`: the service and its headless runners (A0 to A2)

| File | Lines | Covered | Tests |
| --- | --- | --- | --- |
| `main.rs` | 65 | 98.15% | integration `binary.rs` 2 |
| `lib.rs` | 48 | 90.32% | |
| `config.rs` | 53 | 100% | unit `config.rs` 7 |
| `http.rs` | 47 | 95.24% | unit `http.rs` 7, integration `server.rs` 3 |
| `db.rs` | 25 | 100% | integration `migrations.rs` 7, `schema.rs` 1, `seeds.rs` 4 |
| `cli.rs` | 155 | 100% | unit `cli.rs` 9 |
| `check.rs` | 66 | 82.50% | integration `check.rs` 8 |
| `register.rs` | 328 | 93.99% | unit `register.rs` 3, integration `register.rs` 8 |

- **Entry points:** serving on 47450 with `GET /health`; `ssp-app check decode` and `ssp-app check register`, with the flags `--archive`, `--registry`, `--underlying`, `--from` and `--to`.
- **The schema:** `migrations/0001_init.sql` (every table) and `0002_seed_costs.sql` (sessions, index lots and charges, all unverified). They are migrated at start and tested by the integration tests above.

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

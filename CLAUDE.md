# CLAUDE.md

Read [RULES.md](RULES.md) first: it holds the authority order, the rules, how to prepare context and how the documents are kept. Where this file and RULES.md differ, RULES.md wins and this file is corrected. [README.md](README.md) describes the project for readers and governs nothing.

## Where the project stands (2026-10-31)

- **Phase 0 is done** (2026-10-28): rules, documents, `release_manager/`, CI, the remote, the archive surveyed and measured. See [docs/plans/build-log.md](docs/plans/build-log.md).
- **The plans are done** (2026-10-29, P0c to P0e): the operator decided the shape (multi-user, with sharing; strategies only in a visual builder, never compiled in, Python for analytics and charts after each run; per-second and OHLC modes; a columnar replay store; a separate market data API that also serves today; Google then app login; fills at the next second's touch with slippage reported, a slippage percentage and VIX filters adjustable after a run; admin tables for lot sizes, charges and the repo rate; Greeks with the `blackscholes` crate; no backtesting while the market is open), and every part is planned on researched references.
- **The build follows [docs/plans/next/build-order.md](docs/plans/next/build-order.md):** Stage A, the thin slice (a NIFTY straddle from the builder to the dashboard), then Stage B, then Stage C.
- **A0 is built** (2026-10-29, commits `073f80a` to `46b5c0e`, [build log](docs/plans/build-log.md) A0): the Rust workspace (`ssp-core` empty until A1, `ssp-app` and `ssp-feed` serving `/health`), the schema and its unverified seeds, the worker's and the dashboard's scaffolds, the three images (uid 10001) and CI. `cargo test` needs the local Postgres and `SSP_TEST_DATABASE_URL` ([README](README.md), Getting started).
- **A1 is built** (2026-10-30, `82d13f0` to `be9a3a6`, [market data build log](docs/market_data/build-log.md) A1): `ssp-core::archive` reads the index chain files (schemas 1 and 2, `.pN` segments merged by the one timestamp rule, streaming zstd), refuses malformed frames and marks schema-1 days `axis_untrusted`; `ssp-app check decode` reports every file as JSON; the fixtures are written by tickvault's own codec at `5f62a2f`. On `beonedge` all 386 files (384 days, 144 of them schema 1) decoded and matched tickvault's `scan_frames` ([report](docs/market_data/reports/2026-10-30/a1-decode.md)).
- **A2 is built** (2026-10-30, `d668e72` to `321ec32`, [market data build log](docs/market_data/build-log.md) A2): A1's two follow-ups (the six underlyings named, a streaming axis reader so registration never opens `ChainDay`); the registry (keys spelled as security-id-plan §2, dense ids from 1, `registry.v1.log` with CRC-32C records, the lock, torn tails truncated and bad records refused, a golden copy in `tests/fixtures/registry/`), registration in archive order with the rebuild check, `ssp-app check register`, and the calendar (days, expiries, DTE, axis trust, either exchange's session open now). Over the fixtures: 245 ids on 5 source-days, `OPT:NFO:NIFTY:2026-11-03:2420000:CE` id 72, a 28,516-byte log that the rebuild reproduces. On `beonedge` all 390 archived index chain days registered, 10,863 ids in a 1,581,892-byte log, and the rebuild reproduced it ([report](docs/market_data/reports/2026-10-30/a2-register.md)). **Next is A3** when the operator asks.
- **The operator's answers of 2026-10-30** ([build log](docs/plans/build-log.md) A2a, `c402c4d`): rows 29 and 30 confirmed as built (the market data library's SID-3, PRJ-8), and the scope in the operator's words (PRJ-9): StrategySpace backtests and evaluates strategies on what tickvault saves, and the exchange does not matter to it.
- **The scope is in the plans, and a parallel build is planned** (2026-10-30, from `fc65e2f`, documents only, [build log](docs/plans/build-log.md) A2b): one exchange classifier read only for keys, charges, sessions and holidays; the underlyings named by the archive; what can be backtested, `GET /api/v1/market/underlyings` and `GET /api/feed/v1/underlyings` ([manual](docs/manual/underlyings.md)); a SENSEX fixture day with a second golden registry; a memory budget per run met by `DayColumns`; and [parallel-build.md](docs/plans/next/parallel-build.md), three tracks with one prompt each. The operator approved it as written on 2026-10-30 (row 31: rule 16 and REL-3), and the three tracks start with A3, A4's and A5's own parts, and A6.
- **A3 is built** (2026-10-31, the `data` track, `eb51cae` to `648196d`, [market data build log](docs/market_data/build-log.md) A3): the exchange classifier and the admin tables' rows in `ssp-core`; the underlyings named by their folders, an index with no row registered as `unclassified`; the SENSEX fixture day and a second golden registry (`OPT:BFO:SENSEX:2026-10-29:8200000:PE` is id 254); `DayColumns`, a day held as the columns a run reads (NIFTY 2026-10-29 with example A's 10 columns: 13,032 bytes, simulator §2's formula); the clock (at most two open days), the view (nothing after *t*) and Black-76 IV and Greeks; each registered day's market-table row; and the catalogue of what can be backtested. At `74ae945`: 633 tests, 97.61% of lines, and `cargo audit` failing on the `product` track's webpki-root-certs 1.0.9 (RUSTSEC-2026-0383) ([code checks](docs/code-checks.md)).
- **A4 is built** (2026-10-31, the `engine` track, `b1668de` to `ea29696`, [engine build log](docs/engine/build-log.md) A4): `results` writes and reads a run's and a view's files (`ssp_schema` 1, a `.partial` folder renamed when complete); `metrics` gives the thin slice's keys; `costs` charges each fill exactly from the `tables` rows of the underlying's exchange (the reference's example A: ₹62.0251 unrounded, ₹62.03 for the day); `sim` fills market orders at the next second's touch; `adjust` applies a view's filters and slippage percentage to a finished run without rerunning it. A5's parsing of the strategy document (`spec`, `b3fe2f8`) landed with it. 626 tests pass and lines are 97.59% covered ([code checks](docs/code-checks.md)).
- **A5 is built** (2026-10-31, the `engine` track, `65d05dd` to `bab6019`, [engine build log](docs/engine/build-log.md) A5): `backtest::run`, the run's one entry point, checks the document against the run and the catalogue (`E_UNDERLYING`, `W_NOT_BACKTESTABLE`, `not_backtestable`), walks the range's days and runs the builder's steps for example A's features: ATM, ITM, OTM and exact strikes, an entry at a time or within a range, leg stops and targets, re-entry at cost, the overall MTM stop and the time exit. It writes the run's files and its base view. Example A over two fixture days of its own gives every fill worked out by hand. The VIX and DTE filters applied after the run equal the same filters inside it. One document over NIFTY, BANKNIFTY and SENSEX takes each underlying's keys, lot, charges and session. At `e68b992` 715 tests pass and lines are 97.24% covered ([code checks](docs/code-checks.md)).
- **Nothing of the app is deployed.** The VPS is provisioned (2026-10-28), and the edge is live (2026-10-29): the tunnel route, DNS, the nginx site and the Access application `strategy-space` (Google, `beonedgellp@gmail.com`) put `https://strategyspace.beonedge.in` behind sign-in, where `ssp-placeholder` serves a clock page on 47450 until the first deploy removes it. `/srv/dev_stack/STRATEGY_SPACE/data` exists (10001:10001, 750). Still needed: the operator's `.env`: [docs/manual/containers-and-deployment.md](docs/manual/containers-and-deployment.md).
- **Open questions:** row 28 ([market data](docs/market_data/questions.md): the schema-1 index days with untrusted strike axes, left out of runs meanwhile). Row 32 was answered on 2026-10-31: StrategySpace reads only the archive, never tickvault's live folder, and the market data API serves archived days only (the market data library's FEED-3 and FEED-4). Rows 29, 30 and 31 were answered on 2026-10-30: the keys stay spelled as built (the market data library's SID-3), work is held while either exchange's F&O session is open (PRJ-8), and the build may run in parallel tracks on `track/<name>` branches (REL-3, rule 16). A question the build meets goes into its group's `questions.md` from row 33 ([platform](docs/plans/questions.md), [engine](docs/engine/questions.md)). Never decide one in code.
- **The remote is [tamagami-hi/strategy_xspace](https://github.com/tamagami-hi/strategy_xspace)** (private, REL-4); the folder is `~/PROJECTS/strategy_xspace`. Commit to `main` when working alone, or to your track's branch `track/<name>`, landed on `main` by fast-forward (rule 16, REL-3); push only when the operator asks, never a `track/*` branch, and never change the repository's visibility (REL-4: private).
- The operator often drives sessions from a phone. Use `release_manager/status.sh --do <op>` (never the interactive menu) and keep replies short.

## Task map

| Task | Read |
| --- | --- |
| any build work | [build-prompts.md](docs/plans/next/build-prompts.md) §1 (the standing orders), [build-order.md](docs/plans/next/build-order.md), then [architecture.md](docs/plans/next/architecture.md) (every name is fixed there) |
| what is verified: checks, tests, coverage, each module's gaps | [docs/code-checks.md](docs/code-checks.md); while its fingerprint matches, cite it and re-run nothing |
| reading the archive | [tickvault-archive.md](docs/market_data/reference/tickvault-archive.md), then tickvault's `docs/20-data-and-storage/bin-structure-spec.md` and `backend/app/bin_codec/` in `~/PROJECTS/market_data_dwndr` |
| the replay store, security ids, candles | [replay-store-plan](docs/market_data/next/replay-store-plan.md), [security-id-plan](docs/market_data/next/security-id-plan.md), [candles-plan](docs/market_data/next/candles-plan.md), [the survey](docs/market_data/reports/2026-10-28/archive-survey.md) |
| the market data API | [feed-api-plan](docs/market_data/next/feed-api-plan.md) |
| the builder, the simulator, fills, charges, Greeks | [strategy-spec](docs/engine/next/strategy-spec.md), [simulator](docs/engine/next/simulator.md), [the costs reference](docs/plans/reference/indian-market-costs-and-contracts.md) |
| the Python analytics worker | [analytics-worker](docs/engine/next/analytics-worker.md) |
| analytics, sweeps, walk-forward, validation | [analytics-plan](docs/engine/next/analytics-plan.md), [validation reference](docs/engine/reference/validation-and-overfitting.md), [risk reference](docs/engine/reference/return-risk-and-regime-analytics.md) |
| accounts, the API, the dashboard, the database | [accounts-and-access](docs/plans/next/accounts-and-access.md), [http-api](docs/plans/next/http-api.md), [dashboard](docs/plans/next/dashboard.md), [data-model](docs/plans/next/data-model.md) |
| deploying, the VPS, Cloudflare | [release_manager/README.md](release_manager/README.md), [containers-and-deployment.md](docs/manual/containers-and-deployment.md), [architecture.md](docs/plans/next/architecture.md) §7 |
| CI | [.github/workflows/ci.yml](.github/workflows/ci.yml) |

## Rules at a glance (RULES.md governs, by number)

1. No orders, ever.
2. Never deploy unasked; never sudo on the VPS.
3. `.env` is the operator's.
4. The archive is read-only.
5. Unknown stays unknown: no forward fill, no repaired frame, each frame's own axis.
6. No look-ahead.
7. No invented defaults.
8. The VPS is shared: scope every docker command to `strategy_space` and `ssp-*`.
9. Stored formats stay readable by the previous release.
10. Open decisions and gates are the operator's; every other choice is the builder's, recorded in one line.
11. No comments in source.
12. Tests first, in `tests/`; 80% coverage, measured per milestone; never weaken a failing test.
13. Keep it simple.
14. Files under 400 lines, 800 at most.
15. No `#[allow]`; wire every field.
16. One commit per task, and `main` stays linear: alone on `main`, or in parallel on `track/<name>` in `.temp/worktrees/<name>`, rebased and landed by fast-forward, never pushed; the body (up to about 250 words) is the log; the operator's identity only, no attribution lines.
17. Fix classes, not instances.
18. Collect questions; don't stop to ask.
19. Real numbers, measured once, with the command.
20. Trust the code over the docs; settle a conflict once, by RULES.md's Authority table.
21. The docs describe the code by each milestone's end.

Do each thing once: decide, record, read, check and review (RULES.md "Doing each thing once"). Scratch goes in `.temp/<name>/` at the checkout's root (git-ignored), never `/tmp` (RULES.md "Scratch space").

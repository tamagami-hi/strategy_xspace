# Stage A's gate, 2026-10-31

**Written at Stage A's gate on Saturday 2026-10-31, in the operator's checkout on `main`.** The local checks ran from 13:26 to 13:37 IST at `d51fb60`, the push and its CI followed, and CI was read again with `gh` 2.23.0, read-only. This report changes no code, so [code-checks.md](../../code-checks.md) is not touched. Never rewritten; Stage B's gate gets a report of its own.

## Verdict

**The gate counts as approved by the operator, under the instruction below.** The sweep, coverage, the Playwright journey, every milestone's checklist, A7's evidence on `beonedge` and CI on the exact pushed commit all pass. No high or medium finding is open, and RUSTSEC-2026-0383 is settled. Stage B starts on all three tracks.

The operator's conditional approval, Saturday 2026-10-31, verbatim:

> "Stage A's gate: when all three tracks have stopped there, run the stage-gate prompt (parallel-build §7) once in my checkout, citing docs/code-checks.md wherever it already covers main's HEAD. Ask me to push in one line, and wait. If the sweep, coverage, Playwright, every milestone's checklist, A7's beonedge evidence and CI on that exact HEAD all pass, with no high or medium finding left open, take the gate as approved by me and start Stage B on all three tracks. If anything fails or stays open, stop and report."

## The commits

| commit | what it is |
| --- | --- |
| `d51fb6015a0756aa39968ab4638faf2f0eb5c0ef` (`d51fb60`) | `main` when the gate's local checks ran; code `19a7c3b`. All three tracks had landed: `git log main..track/<t>` printed nothing for `data`, `engine` and `product`. |
| `f090b54` | test(worker): let the audited child read the interpreter's urandom. Test-only, made alone on `main` after CI's Python job failed on `d51fb60`. |
| **`d0ff4a583027d9fa445528524d540f51ae955aae` (`d0ff4a5`)** | docs(checks): record the Python fix at Stage A's gate. **The pushed `main`** (`git ls-remote origin refs/heads/main`), and the commit the gate's CI ran on. Code fingerprint `f090b54`. |
| `0f26333` | the operator's docs(readme), local and unpushed; it changes only `README.md`. |

Every commit has the one identity, `tamagami-hi <193059379+tamagami-hi@users.noreply.github.com>`, with no trailer, and `main` holds no merge commit.

## The sweep, coverage and Playwright: cited from code-checks.md

The fingerprint command that [code-checks.md](../../code-checks.md) prints gives `f090b54` at `d0ff4a5` and at `0f26333`, and the record's fingerprint is `f090b54`. So the record is the verification, and nothing was re-run (RULES.md "The code-check record"). It rests on the `product` track's whole sweep at `19a7c3b` (12:47 to 12:50 IST), and on `ruff check` and `pytest --cov` at `f090b54`, the only code change since. `git diff --stat 19a7c3b..d0ff4a5` over the code paths lists only `tests/python/ssp_worker/test_child_audit.py`, 14 lines in and 5 out.

| check | the record (code `f090b54`) |
| --- | --- |
| `cargo fmt --check` | pass |
| `cargo clippy --all-targets --locked -- -D warnings` | pass, no warnings |
| `cargo test --locked` | 808 passed, 0 failed, 0 ignored: `ssp-core` 530, `ssp-app` 100 unit and 169 integration, `ssp-feed` 6 and 3 |
| `cargo llvm-cov --workspace --locked --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80` | lines 96.95% (17,367, 530 missed); regions 93.56%; functions 95.45% |
| `cargo audit` | pass, 357 crates; one allowed warning, RUSTSEC-2024-0436 (`paste`, unmaintained) |
| `(cd python && uv run --locked ruff check && uv run --locked pytest ../tests/python --cov=ssp_worker --cov-fail-under=80)` | clean; 94 passed, 90.86% of 722 statements |
| `(cd ui && npm run typecheck && npm run coverage && npm run build && npm audit --omit=dev --audit-level=high)` | pass; Vitest 76 passed in 21 files, lines 98.98%, branches 89.43%; JS 384.87 kB; 0 vulnerabilities |
| Playwright (`npm run e2e` against `ssp-app` built at `19a7c3b`) | 2 passed in 4.5 s: `smoke.spec.ts` and `journey.spec.ts`. The first attempt found 127.0.0.1:47450 taken and stopped, as `reuseExistingServer: false` means it to; the second, with the port free, passed. |
| `bash -n` on the release scripts; `./release_manager/status.sh --do validate` | 17 files pass; validate passes |
| the two env examples' keys | the same 33 keys |
| ShellCheck; the `app`, `feed` and `worker` images | CI only: green in run 41188902369 (below) |

CI's own numbers on `d0ff4a5` agree with the record: `cargo test` 530, 100, 169, 6 and 3 passed; llvm-cov's TOTAL 96.95% of 17,367 lines; the Python job 94 passed at 90.86%.

## Every milestone's checklist, checked again on main

Each item of build-order's Delivers, Tests and Evidence was found on `main` by path and test name. None is missing, and `f090b54` changes none (B6's audit test keeps its name).

| milestone | verdict | what was found |
| --- | --- | --- |
| A0 | met | The workspace (edition 2024, toolchain 1.98), `python/` with `uv.lock`, `ui/` (Vite, React, TanStack Router and Query, `.nvmrc` 24), the test folders, migrations `0001` and `0002`, three Dockerfiles with `USER 10001:10001`, and CI's eight jobs. `schema.rs`, `seeds.rs`'s three tests and both `binary.rs` tests; the image jobs green in CI. |
| A1 | met | `ssp-core::archive` and `check decode`; the fixtures from tickvault's writer and `tests/fixtures/broken/`; `framing.rs`, `chain/frame.rs`'s three, `chain/scan.rs`'s two, `order.rs`'s three, `source.rs` and `check.rs`. Evidence: [a1-decode](../../market_data/reports/2026-10-30/a1-decode.md), 386 files on 384 days, none refused, every file matching `scan_frames`. |
| A2 | met | `registry` and `calendar`, `check register` and `registry_check`; `register.rs`'s two, `rebuild.rs`, `calendar/market.rs`'s six, `golden.rs`'s four and the integration `register.rs` (9). Evidence: [a2-register](../../market_data/reports/2026-10-30/a2-register.md), 390 source-days, 10,863 ids, a 1,581,892-byte log reproduced by the rebuild. |
| A3 | met | `exchange`, `tables`, `catalogue`, `clock`, `view`, `greeks` and `chain/day.rs`; no `FrameRefusal::ALL`, no `ChainDay`, and `FrameRef` without `sequence`. The tests the checklist names, `sensex_s_chain_is_served_under_its_own_ids_with_atm_82000` among them; `registry_check` writes the market rows (`f3baf4d`). |
| A4 | met | `sim`, `costs`, `results`, `metrics` and `adjust`; `charges.rs`'s two (₹62.0251 unrounded, ₹62.03 for the day), `book.rs`'s two, `table.rs`'s byte-identical test and `adjust/view.rs`'s two. |
| A5 | met | The interpreter and `backtest::run` with `E_SERIES_FOR_MODE`, `E_BAR_TIMEFRAME`, `E_UNDERLYING` and `W_NOT_BACKTESTABLE`; `tests/fixtures/examples/` with its generator; `example_a.rs`, `entry.rs`'s two, `validate.rs`, the class test in `filters.rs`, `resolution.rs`'s three (lots 65, 30 and 20; ids 253 and 254) and `run.rs`'s refusal. |
| A6 | met | Every route of build-order A6 in `http.rs`, `?adjustment`, the feed's role, the admin forms and `admin reset-password`. `access.rs`, `isolation.rs`, `strategies.rs`, `queue.rs`, `hold.rs`, `open.rs`, `feed_role.rs`, `adjustments.rs` (one trial, none for the same settings again), `underlyings.rs` and `runs.rs` (422 `not_backtestable`, no job). RUSTSEC-2026-0383's fix `a4dca4e` landed before A6's docs commit `c6e540e`. |
| A7 | met | Login, the builder and its underlying picker, run setup, jobs, the results page, the adjustments panel and the market banner; `check run` (`check_run.rs`, `admin_rows.rs`). Vitest in 21 files and `ui/tests/e2e/journey.spec.ts`. [The platform's build log](../../plans/build-log.md) "Decided" records Playwright failing on a taken 47450. |
| B1 | met | `archive/matrix/` and `segment.rs` with their tests. Evidence: [b1-decode](../../market_data/reports/2026-10-31/b1-decode.md), 518 files, none refused, 518 of 518 matching `scan_frames`. |
| B3 | met | The IDX, OPT, FUT and EQ keys, `kite_token` and `lot_size` attributes, `catalogue/matrix.rs`, with their tests. Evidence: [b3-register](../../market_data/reports/2026-10-31/b3-register.md), 516 source-days as 12,614 ids reproduced by the rebuild, 390 market rows, all 223 F&O stocks. |
| B6 | met | `python/ssp_worker/` and `jobs/analysis.rs`; `test_child_audit.py`, `test_hold.py`, `test_market_hours.py`, `test_limits.py`, `test_child.py` and the triggers. Evidence in [the engine's build log](../../engine/build-log.md) B6: one analysis per run and per new adjustment, a byte-identical report. B7 takes the look-ahead test and the agreement with `metrics.json`, as B6's "Not done" says. |

## A7's evidence on beonedge: confirmed

From [a7-run](a7-run.md) and [a7-run.json](a7-run.json), and the platform's build log A7:

- **The command:** `ssp-app check register`, then `ssp-app check run` with example A, in `ssp-check-a7`, from `ssp-app:a7-efa76ea` (117 MB) loaded by `docker save | ssh beonedge docker load` (132.0 s) and removed on both machines afterwards. The container ran as `10001:10001` with `--network none`, `--read-only` and the archive at `/data/archive:ro`.
- **tickvault idle:** checked at 11:06:41, 11:08:53 and 11:16:40 IST, a Saturday, with the shared lock held throughout.
- **The days:** 69 NIFTY dates, 2026-07-23 to 2026-10-30; 28 left out as `axis_untrusted` (schema 1, row 28); 41 ran, 40 traded.
- **Wall time:** `check register` 427.3 s, `check run` 36.6 s.
- **The numbers:** base view net ₹34,896.51 over 98 trades; under 0.25% slippage and VIX above 15.00, net ₹15,016.11 over 17 trades.
- **Memory:** `VmHWM` 180,540 KiB, 45.9% of the job's 384 MiB; the largest open day, 2026-10-14, 94,064,016 bytes, 56.1% of the 160 MiB day budget.
- **The machine:** `beonedge`, x86_64, 8 cores, 14 GiB. The JSON agrees: `left_out` 28, `peak_rss_kib` 180540.

## Findings and open items

- **Stage A's review findings, 3 high and 14 medium, are all settled.** A3 had 1 high; B3 2 high and 1 medium; A4 1 medium; A5 2 medium; A6 6 medium; A7 4 medium. B1 and B6 were approved with none. Every fix is on `main`: `f3baf4d`, `abebb74`, `f2380c7`, `b409252`, `796d0e9`, `33baac5`, `d44edd7`, `37cddcb`, `aeb22cc`, `b8d8a9c`, `8c27037`, `91b4fab`, `d82f056`, `74169e9`, `28fbb5c`, `19a7c3b` and `d51fb60`. Each track's follow-up settled its last milestone's fixes, and no track left an open-findings file.
- **CI's failure on `d51fb60`** was no review finding. CPython read `/dev/urandom` before `getrandom()` was ready, and the audit test did not allow it. `f090b54` allows it read-only; a write to it, and `/dev/zero`, still fail ([the engine's build log](../../engine/build-log.md) B6a).
- **Open, with no finding:** the market banner does not name an unverified brokerage plan row (A7); `check_run_report.rs`'s refusals are mapped with no test (A7, 30.30% covered in the record); the live folder's remaining mentions in the plans go before B10 (`data`'s).
- **Questions:** only row 28 is open ([market_data/questions.md](../../market_data/questions.md)), and its conservative reading, schema-1 days left out, is built. The next row is 33.
- **RUSTSEC-2026-0383 is settled.** `a4dca4e` is on `main`, `Cargo.lock` holds `webpki-root-certs` 1.0.11, and CI's "Dependency advisories" step (`cargo audit`) passed on `d0ff4a5`: 1,395 advisories over 357 crates, with only the allowed RUSTSEC-2024-0436 warning.

## CI (gh 2.23.0, read-only)

This `gh` has no `gh run list --commit`, so the runs were found with `gh run list --branch main --limit 30 --json databaseId,headSha,status,conclusion,workflowName,event,createdAt,url` filtered by `headSha`, and read with `gh run view <id> --json conclusion,headSha,jobs` and, for the failed job, `--log-failed`. Nothing was rerun, cancelled or dispatched.

| run | head | event | created (IST) | conclusion |
| --- | --- | --- | --- | --- |
| [41188902369](https://github.com/tamagami-hi/strategy_xspace/actions/runs/41188902369) | `d0ff4a5` | push, `main` | 14:59:37 | **success**, all 8 jobs |
| [41187840222](https://github.com/tamagami-hi/strategy_xspace/actions/runs/41187840222) | `d51fb60` | push, `main` | 14:43:55 | failure: the Python worker only |

Run 41188902369's jobs, every one `success`: Rust workspace (124501430210: fmt, clippy, test, coverage of at least 80% of lines, dependency advisories), Python worker (124501430199), Dashboard (124501430235), Dashboard end to end (124501430264), Release scripts (124501430126), Image app (124501430260), Image feed (124501430194), Image worker (124501430248).

Run 41187840222: Python worker (124498276330) failed with `1 failed, 93 passed`. `test_child_audit.py::test_the_child_opens_nothing_outside_its_folder_but_the_interpreter_s_files` asserted `['/dev/urandom'] == []`. Its other seven jobs passed.

**The gate's CI is run 41188902369, on the exact pushed `main`, `d0ff4a5`,** whose code is the record's fingerprint `f090b54`. Local `main` adds only the operator's docs-only `0f26333` and this report, so the same result covers its code.

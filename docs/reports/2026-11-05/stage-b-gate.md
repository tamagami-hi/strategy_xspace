# Stage B's gate, 2026-11-05

**Written on Thursday 2026-11-05 in `.temp/worktrees/engine`, on `main` at `d894c35`, whose code is `f1cace2`.** Each item of [build-order](../../plans/next/build-order.md) §2 was read against `main`, by path and test name, and where a claim needed it against the code. The sweep ran once, at `f1cace2`, and is cited here, not repeated: this report changes no code. Never rewritten.

## Verdict

**Awaiting the operator.** The gate is the operator's (rule 10) and it is not closed by this report. CI is green on `52a2927` (run 42014206841, all eight jobs), after three failed runs whose findings are in the CI section. The local sweep is green, and every milestone's work is on `main`, with what is not met listed under each one and under the limits below.

What the operator must do:

1. Read "What to look at first", below.
2. Decide the gate, and say so. Until then Stage C does not start.

`main` is pushed: the operator asked for each push, and CI has been read.

## The commits

| commit | what it is |
| --- | --- |
| **`f1cace2e63b0405743419cea8f33c829f04875d5` (`f1cace2`)** | The code the sweep ran on, and the code fingerprint: `checks_fingerprint` prints record `f1cace2`, main `f1cace2`, stands true. |
| `d894c35` | `main` when this report was written: `f1cace2` and one `records:` commit. |
| `4c4a60f` | The close's docs commit: this report, the three plans at their new paths, the front pages and `CLAUDE.md`. Documents only; the fingerprint stays `f1cace2`. |
| `350d137` | Removes the three plans' old paths, which `4c4a60f` left behind. Documents only. |
| the commit after it | Writes the ledger's block into `CLAUDE.md` and names these commits here, which `350d137`'s body says it did and did not. Documents only. |
| `d0ff4a5` | The last `main` pushed before Stage B's close, and Stage A's gate. |
| `a034b29` | CI's workflow: the end-to-end job installs the worker, and the Rust job frees disk before coverage. |
| `1f6ef2e` | The worker's child leaves before Arrow can hold its exit. |
| `3ec1406` | A market read's test waits for the read to begin. |
| **`7561da7`** | `compare` answers nothing for identical series, or an error not above zero. The code fingerprint now. |
| **`52a2927`** | `7561da7` and its `records:` commit: the commit CI passed. |

## The sweep at `f1cace2`

2026-11-05, 12:11 to 12:26 IST, on `falcon`, one step at a time, at a lowest available memory of 7,433 MiB, nothing killed. HEAD and the hash of every code path were the same before and after, and the tree was clean. No step failed, no test was skipped, ignored or retried, and nothing was rerun.

| check | command | result |
| --- | --- | --- |
| format | `cargo fmt --check` | pass |
| lints | `cargo clippy --all-targets --locked -- -D warnings` | pass, from a cold `target/` |
| Rust tests | `cargo test --locked` | **2,612** passed, 0 failed, 0 ignored: `ssp-core` 1,787; `ssp-app` 203 unit, 522 integration; `ssp-feed` 89 unit, 11 integration |
| Rust coverage | `cargo llvm-cov --workspace --locked --no-report`, then `report --ignore-filename-regex '/tests/' --summary-only --fail-under-lines 80` | lines **96.59%** (45,650 of 47,264); regions 93.23%; functions 94.60%. `ssp-core` 97.05%, `ssp-app` 96.43%, `ssp-feed` 91.73% |
| advisories | `cargo audit` | 0 vulnerabilities over 360 crates; one allowed warning, RUSTSEC-2024-0436 (`paste`, unmaintained) |
| worker lints | `uv run --locked --no-sync ruff check`; `ruff format --check . ../tests` | pass; clean |
| worker tests | `uv run --locked --no-sync pytest ../tests/python --cov=ssp_worker --cov-fail-under=80` | **854** passed; `ssp_worker` **98.11%** (3,734 of 3,806 statements); 5,825 warnings, 5,763 of them `hmmlearn`'s NumPy deprecation |
| dashboard | `npm run typecheck`, `npx tsc -b --force`, `npm run build` | pass |
| Vitest | `npm run coverage -- --maxWorkers=6` | **998** passed in 95 files; lines **98.67%** (4,032 of 4,086), branches 94.65%, functions 98.41% |
| Playwright | `npx playwright test --reporter=list,json` against `cargo build --locked -p ssp-app` | **40** passed in 7 files, 0 failed, 0 flaky, 0 retries |
| npm advisories | `npm audit --omit=dev --audit-level=high --json` | 0 |
| release scripts | `bash -n` on 17 scripts; ShellCheck 0.11.0 `-x -S error`; `paths_validate strategy_space`; `./release_manager/status.sh --do validate` | pass |
| env examples | the two files' keys compared | equal, 34 keys each, `SSP_LOT_MASTER_URL`, `SSP_CACHE_DIR`, `SSP_CACHE_BUDGET_GIB`, `SSP_FEED_BIND`, `SSP_FEED_DATABASE_URL` and `SSP_FEED_ACCESS_AUD` among them |
| whitespace | `git diff --check 9881969 HEAD` over the code paths | pass |

**The sweep builds no image; CI did, at `52a2927`, all three.** Before that: The three images were last built by CI on `d0ff4a5`; B2's and B10's evidence built `ssp-app` and `ssp-feed` images of their own at `c1e538d`. So the images at this code are CI's to prove.

## Every milestone, against main

Build-order's Stage B table gives each step what it widens and its evidence, and no list of tests, so "Tests" here are those the milestone's plan names.

### B1, the reader: met

- **Delivers:** `crates/ssp-core/src/archive/matrix/` reads the stock (L5) and index F&O matrices and their header-axis segments.
- **Tests:** with their code; `ssp-app check decode` reports `matrix_days`.
- **Evidence:** [b1-decode](../../market_data/reports/2026-10-31/b1-decode.md): 518 of 518 files decoded and matched tickvault's `scan_frames`, none refused. Unchanged since Stage A's gate.

### B2, the store: met, with two targets moved by the operator and reads only warm

- **Delivers:** `crates/ssp-core/src/store/` holds the streaming transcoders, the positional reader (`read_exact_at`; build-order says so, and no mmap exists), the manifest and atomic publication, the budget and eviction. `crates/ssp-app/src/jobs/transcode.rs` is the job, with `ENCODING`. After a close: `days_newly_registered_are_transcoded_after_the_check_when_a_budget_is_set`; on request and held: `a_transcode_asked_in_the_session_waits_for_the_close`. With no budget: `with_no_budget_nothing_is_transcoded`.
- **Tests:** `tests/unit/core/store/` (17 files), `tests/integration/app/store_jobs.rs`, `check_store.rs`, `admin_storage.rs`.
- **Evidence:** [b2-store](../../market_data/reports/2026-11-04/b2-store.md), each with its command. Seek 1.26 ms against 50; a stored index day 0.289 s against 0.5; a first replay 0.641 s against 1; a crossing 14.2 ms against 100; a transcode's `VmHWM` 91.0 MiB of 96. Block length, codec and orientation were chosen from those runs.
- **Not met as first written:** `registry_check` took 12.05 s against 10 and a STOCKS transcode 55.6 s against 30. CACHE-4 moved the targets to 15 s and 60 s, so they are met as moved. The report keeps the first targets, and its table says **no** beside both.
- **Plainly:** every read is warm, since dropping the page cache needs `sudo`. `check store` reads NIFTY alone. The last measured image held `80ed097`'s two source files before that commit reached `main`.

### B3, the registry: met

- **Delivers:** stocks, stock and index futures, VIX, both index spots, Kite tokens as attributes, the market rows and the catalogue's four kinds, each F&O stock NSE's.
- **Tests:** a third golden registry; `register_matrix.rs`, `register_market.rs`.
- **Evidence:** [b3-register](../../market_data/reports/2026-10-31/b3-register.md): 516 source-days, 12,614 ids reproduced by the rebuild, 390 market rows, all 223 F&O stocks. B2's run on 2026-11-04 took it to 12,975 ids over 540 source-days, and the rebuild reproduced those too.

### B4, the simulator: met, but for what C1 holds

- **Delivers:** `same_touch` and `ltp` beside `next_touch`; `Intent::Limit` and `Intent::StopMarket` in `sim/intent.rs`; BTST and positional holds; expiry settlement with SIM-6 and SIM-7; derived bars; the replay session in `crates/ssp-app/src/replay/`, a strategy refused during the session (`a_replay_with_a_strategy_is_refused_while_the_market_is_open`, `once_the_market_opens_a_strategy_neither_plays_nor_seeks_nor_steps`).
- **Tests:** `tests/unit/core/sim/` and `tests/unit/core/backtest/`: `holds`, `expiry.rs`, `matrix_hold.rs`, `matrix_equity.rs`, `matrix_dte.rs`, `candle_close.rs`, `models.rs`; `sim6_intrinsic_exercise_is_exact_for_each_quantity_and_rate_date_without_a_selector`.
- **Evidence:** the look-ahead [checklist](../../market_data/reports/2026-11-03/b4-data.md#the-scoped-checklist) is recorded. `a_store_backed_day_writes_the_bytes_of_an_archive_backed_day_but_its_source` holds every file byte for byte but `daily.parquet`, then that row by row with `data_source` set aside. `tests/integration/app/replays/as_a_run.rs` holds each fill and all the metrics to a one-day run.
- **Not built:** `ohlc` and `hybrid` runs, `next_bar_open` and the broker-candle boundary, each refused and C1's. No builder rule places a limit or a stop, so those two intents have no reader in a run; build-order says so. [Simulator](../../engine/next/simulator.md) §9's flag on a stock held across a lot change was promised and is not built.

### B5, the builder: met, but for a run that reads `candles()`

- **Delivers:** `crates/ssp-core/src/expr/` and `spec/`: all of SPEC-1's strike rules (`closest_premium`, `straddle_width`, `closest_delta`, `chain_pick` among them), overall risk, trailing, every re-entry, momentum, range breakouts, the expression language, every indicator, every filter with regimes.
- **Tests:** `tests/unit/core/backtest/`: `strikes.rs`, `leg_risk.rs`, `overall.rs`, `hybrid_stop.rs`, `reentries.rs`, `lazy.rs`, `breakout.rs`, `overall_momentum.rs`, `conditions.rs`; `tests/fixtures/indicators/` from TA-Lib; `a_regime_filter_after_the_run_gives_exactly_the_same_filter_inside_it`.
- **Evidence:** example A in `example_a.rs`; example B in `example_b.rs`, `example_b_reproduces_its_hand_written_fills_over_its_warm_up_days`, against `tests/fixtures/examples/matrix-runs/example_b.py`.
- **Not met, by rule 12:** the reader and validation tests of tasks 3 to 5 passed from their first run, with no hand break on record. A rule 12 proof is missing for them, though nothing shows them wrong.

### B6, the worker: met

- **Delivers:** `python/ssp_worker/`, its supervisor and child, the hold, the limits, the views Rust writes.
- **Tests and evidence:** `test_the_child_opens_nothing_outside_its_folder_but_the_interpreter_s_files`, `test_the_same_view_and_seed_give_byte_identical_outputs_in_two_processes`, `test_hold.py`, `test_limits.py`; one analysis per trigger in `an_automatic_analysis_reads_its_status_then_its_outputs` and `concurrent_duplicate_followups_register_one_analysis_and_one_job`.

### B7, analytics: met, but for two analyses that were never built

- **Delivers:** every key of analytics-plan §2 for every view (`tests/unit/core/metrics/`, `stored_metrics.rs`); sweeps and waves (`tests/unit/core/sweep/`, `sweep_job.rs`, `a_wave_runs_each_trial_exactly_as_a_run_of_its_own_on_any_number_of_threads`, `a_wave_holds_what_fits_the_budget_and_never_less_than_one_trial`); walk-forward and the ledger (`walk_forward.rs`, `walk_forward_held.rs`, `k_trials_m_runs_and_j_adjustments_raise_the_family_s_n_and_the_dsr_uses_it`); the hold-out (`holdouts.rs`, `holdouts_in_flight.rs`); the worker's analyses and figures (`tests/python/ssp_worker/analyses/`, 22 files). ANA-11's four: `crates/ssp-core/src/exposure/`, `smile`, `psr_benchmark` and `ssp-app check signature`, with `market_read.rs`, `market_read_smile.rs`, `check_signature.rs` and [the signature report](../../market_data/reports/2026-11-05/signature.md).
- **Tests:** analytics-plan §12 is on `main`, look-ahead by deleting later days among them (`test_a_forecast_is_unchanged_when_every_later_day_is_deleted`).
- **Evidence:** each statistic against a stated tolerance: `tests/fixtures/examples/metrics/` for §2's, `tests/fixtures/validation/` for the is-it-real figures, `tests/fixtures/greeks/` for `py_vollib` and the smile, `tests/fixtures/exposure/` for the attribution, and `test_rust_agreement.py` for Rust against the worker. These are fixed series, not real days.
- **Not built:** the random-entry null and the noise test (§13).
- **Not measured:** a real day's attribution residual, every budget on `beonedge`, and any family above 5,000 trials against a job's 384 MiB. Build-order asks for none of these, and each is under the limits.

### B8, the dashboard: met as build-order words it, and thinner than "a journey for each page"

- **Delivers:** every page is on `main` ([dashboard](../../plans/next/dashboard.md) §1 to §11), and what is not built is its §13.
- **Tests:** 998 Vitest tests, 98.67% of lines.
- **Evidence:** 40 journeys in `ui/tests/e2e/`: `smoke` 1, `journey` 1, `documents` 2, `pages` 17, `arriving` 12, `reading` 4, `upkeep` 3, on the real app and worker. A journey at 60x counts the updates.
- **Not met in the plain sense:** ten admin pages are proven only to open; their writes are Vitest's, but for creating a user and entering a rate. The session hold is shown with `market/status` answered by the journey, since the server has no test clock. No journey ran an equity leg. Real CPCV and compared-Sharpe numbers are held in Vitest alone. Most phone layouts are unmeasured.

### B9, accounts: met

- **Delivers:** the admin's routes (`admin_*.rs`), lots with `fo_mktlots.csv` (`admin_import.rs`), the daily refresh (`lot_refresh/`, SIM-8), copies (`copies/`), the audit log (`admin_audit*.rs`), rate limits and quotas (`limits/`). The pages are B8's.
- **Tests and evidence:** [accounts-and-access](../../completed/accounts/accounts-and-access.md) §8's list is on `main`: `tests/unit/core/access/`, `login.rs`, `sessions.rs`, `seed.rs`, `secrets.rs`. The sharing table: `each_check_answers_the_owner_the_grantee_and_the_admin_as_the_sharing_table_says`. Every route: `every_user_route_answers_the_owner_grantee_stranger_and_admin_as_the_table_says` in `isolation_routes.rs`. A stream ends with its session: `the_job_stream_sends_the_callers_job_changes_and_ends_with_the_session`.

### B10, the feed: met at `c1e538d`, not re-run since

- **Delivers:** `crates/ssp-feed/`, `crates/ssp-core/src/feed/`, over finished archived days only, with no tailer and no broker request; `GET /api/feed/v1/underlyings`; the read-only role; [the manual](../../manual/feed-api.md).
- **Tests:** `tests/unit/feed/`, `tests/unit/core/feed/`, `tests/integration/feed/`; `with_the_feeds_grants_alone_it_reads_its_tables_and_answers_the_apps_catalogue` compares the catalogue field by field.
- **Evidence:** [b10-feed](../../market_data/reports/2026-11-04/b10-feed.md): every documented example answered as documented, from the archive and from the store, on `beonedge`.
- **Not met at HEAD:** that run was an image of `c1e538d`, before the second review's `569d3c9`, `fea9448`, `b52a7f0` and `54c1326` changed the pages and the limits. Nothing was re-run on `beonedge`, so the 12 MiB page and everything after it stand on tests and a synthetic day. On `beonedge`, `underlyings`' parity is by length alone, since `ssp-feed check` keeps no bodies.

## The limits: what Stage B closes without

Each line says what is not built, not run or not measured, and where its plan or report holds the detail. Nothing here is a number known to be wrong.

### Waiting for a later stage

- **OHLC is not built:** `ohlc` and `hybrid` runs, `next_bar_open` and a strategy that reads `candles()`. It is after 2026-11-10.
- **C1, C2, C3:** broker candles wait for tickvault's files (BAR-4), SPAN margin for the operator, and the first deploy for the operator and the `.env`. Nothing of the app is deployed, so nothing here has run under load, in its containers, behind Access.

### Not built

- **The random-entry null and the noise test** ([analytics-plan](../../engine/next/analytics-plan.md) §13).
- **The flag on a stock position held across a lot change:** a corporate action is neither adjusted nor flagged ([simulator](../../engine/next/simulator.md) §9).
- **Limit and stop-market orders from a strategy:** built in `sim`, and no builder rule places one.
- **Replays of futures and stocks:** `422 unconfigured`, since a replay holds an index's chain day alone.
- **A cache of decoded blocks,** and a transcode behind the first replay of a day not stored.
- **Routes with no reader:** `GET /strategies/schema`, `format=arrow` and `sort` on `GET /sweeps/{id}/trials` ([dashboard](../../plans/next/dashboard.md) §13).

### Never run end to end, or by a browser

- **No browser drew real CPCV or compared-Sharpe numbers:** the fixture has seven days, `compared_sharpe` needs 11, and CPCV's row reads unknown in every journey. The known values are held in Vitest alone.
- **No journey ran an equity leg:** the fixture holds no stock, so a stock draft is checked by the validator alone. Equity legs are proven in Rust.
- **Phone layouts are unmeasured** on the builder, run setup, sweeps, compare, the analysis page and the replay, which was read once over a mock. The run page's six tabs and the eleven admin pages are held at 375 px by a journey.
- **The admin journeys prove pages open:** ten open with nothing refused, and their writes are Vitest's, but for creating a user and entering a rate.
- **The first real lot refresh is the check of the file's shape.** It has run only against a fixture written from the columns the operator gave, and the container needs HTTPS out to `images.dhan.co`.
- **`greeks=1` on the feed was not exercised with a rate on `beonedge`,** and `underlyings`' parity there is by length, since `ssp-feed check` keeps no bodies.
- **No test reads a `validation.json` written by Rust through the worker:** its shape was checked by reading `report.rs`.

### Measured only in part

- **Analytics' budgets are measured on `falcon` only** ([analytics-worker](../../engine/completed/analytics/analytics-worker.md) §7). `beonedge` has measured none.
- **R-sweep's timings** were taken before VAL-5 and Chan's merge and not repeated, and no family above 5,000 trials was measured against a job's 384 MiB.
- **Cold reads are unmeasured:** dropping the page cache needs `sudo`, so the store's targets and a `market_read`'s day are warm figures. `check store` reads NIFTY alone, once per encoding.
- **Attribution's real-day residual is unmeasured,** and its 300-second step comes from a simulation with assumed noise. `check run --attribution` has not run on real data ([analytics-plan](../../engine/next/analytics-plan.md) §7).
- **The smile was not run on `beonedge`,** so how often expiry-day rows read `call_unreached` or `put_unreached` is unknown, and `day_rows`' times predate σ_ATM moving to the forward.
- **Nothing was measured on `beonedge` for B4 or B5,** and build-order asks for no such evidence.
- **`psr_benchmark`'s cost** is one more `probabilistic` call per view, not measured.

### The market data API's limits

- **Its limits are measured on a synthetic day on `falcon`,** not re-run on `beonedge`'s real day: peaks of 52.8 to 127.9 MiB under `MemoryMax=256M`, 156.3 on a scratch build that is not the shipped binary. Summing the limits gives about 200 MiB, whose 20 MiB base is an allowance, not a measure.
- **Its allocator settings exist only in the image:** `MALLOC_ARENA_MAX=1` and `MALLOC_MMAP_THRESHOLD_=131072` in `docker/feed.Dockerfile`, enforced by nothing in code or tests. A binary run without them peaked 205.4 MiB on 12 maximal pages one at a time.
- **A single-day read is not stopped when its client leaves:** four forced snapshots with a field unknown all day ran about 1,770 s and emptied the pool, at 84.7 MiB, so no memory risk. Only candles check.
- **The departed-candle stop is proven by tests only.**
- **On SIGTERM the process waits for running blocking reads,** so that forced run took 1,771 s to exit.
- **A candle read can spend its 15 minutes before answering `413`:** a span the plan allows can run out, at about 1.35 s a security-day on `beonedge`.
- **At 0.5 CPU a burst can answer `429` to small readers:** `chain` requests waiting behind large ones can pass the 10 s wait, and streams take CPU outside the pool and the slots.
- **A slow reader that keeps taking bytes is not cut:** the stall is 30 s with no byte written. A wide stream rescans the day per 1 MiB page.

### What a result can and cannot say

- **A real run with no rate row reads unknown:** attribution's parts read `no_risk_free_rate`, the smile's rows `no_rate`, a delta strike rule stays unresolved, and a Sharpe ratio reads "of P&L". The seeds hold no `risk_free_rates` row, and the repo rate is the operator's to wire.
- **Charges come from unverified seeded rows** until the admin verifies them (SIM-4), and a net figure with no brokerage plan reads "excl. brokerage".
- **The archive is short:** 44 usable sessions per index at the signature run of 2026-11-05, the schema-1 days staying out (SRC-7). Every p-value and ratio says so beside its minimum track record length.
- **A finished run's benchmark can't change:** a different one is a new run, and a trial. Sweeps, hold-outs and the compare page carry none.
- **CPCV is unknown for a held strategy,** and PBO is marked unpurged, because cross-validation works on whole sessions and cannot drop one trade (VAL-9).
- **VAL-7 on short windows, reasoned and not measured:** a tested trade still open at its window's end goes, and VAL-8 goes with it, since the trial runs again with no entry from that trade's decision on (`97c4226`). So a window about as short as the strategy's hold can keep only the trades that closed early, or none. Its stitched figures would then lean towards those trades, or read near zero. That comes from reading the rule and the code. Only the fixture's days have exercised it (`a_tested_trade_open_at_its_window_s_end_is_dropped_and_the_earlier_ones_stay`), no walk-forward of a held strategy has run on real data, and how far the figures lean, and which way, is unknown. `trades_dropped` counts what went.
- **A plain run or sweep of a BTST ending with a position open** has an unknown last day, so its `net_pnl` and a sweep's objective are null. Only a walk-forward purges.
- **A family is one exact range** (VAL-6): a range one day different starts a new count, so the deflated Sharpe ratio is less strict than VAL-1 intends. To be looked at after Stage B.
- **R-sweep's Sharpe ratio is of P&L,** with no risk-free deduction, so it reads above `sharpe` where a rate is in force.
- **Documents reading a future or an option by name are stale before `a511b33`,** and nothing stored marks them: before `6f94d14` the read was unknown on every day, and between the two a chain run lost every day with no matrix.
- **`realised_var_1s` compares an index only with its own past:** it reads high on some indices and low on others ([the report](../../market_data/reports/2026-11-05/signature.md)).

### Left in the code, known

- **The report tables hold Greeks and IVs as results:** `tables/attribution_book.parquet` and `tables/smile.parquet`, inside the run's folder, though `view/` goes.
- **A failed or cancelled market read keeps its `view/`** until the analysis is asked for again or the run is deleted.
- **The replay** takes no brokerage plan and names no cost rows, and says so in words.
- **Two `ssp-app` on one data folder:** a run claimed before registration finished ended done with 0 of 7 days traded and no reason. The setup is unsupported and the cause not fully proven, but a silent zero is worth a look.
- **The store:** a source added to the archive for a stored day is not noticed, no golden store guards rule 9 yet, `Catalog::lookup` has no caller in `src`, and `rebuild_check` has no stop flag.
- **`Reader::object`'s `unbuilt` argument** is dead code, left in place.

### For the operator

- **How the repo rate is used.** Until then attribution's residual stays unmeasured.
- **Whether ANA-12 allows the report tables above,** and whether its text, which names Greeks alone, should widen to the smile, which follows it on the coordinator's word.
- **Whether a failed or cancelled market read should lose its `view/`,** which needs `ssp-app` too, for a lease lapse and a queued analysis cancelled.
- **Whether a longer interval replaces `realised_var_1s`.**

## The decisions of 2026-11-04 and 2026-11-05

All the operator's. `tally decision list` holds each with its status; the rows are answered, and none is open.

| id | day | what it says | row |
| --- | --- | --- | --- |
| SIM-8 | 11-04 | Lot sizes refresh daily from the broker's public master, and an equity's lot comes from the same file | 36 |
| ENG-10 | 11-04 | A matrix day's DTE is its nearest expiry | 37 |
| SPEC-6 | 11-04 | A DTE filter on an equity-only strategy is the user's choice at run setup, recorded, not a refusal | 37 |
| ANA-8 | 11-04 | A strategy sets its own ruin level; with none, equity reaching zero | 38 |
| SPEC-7 | 11-04 | `hybrid_stop_loss` names a mode, `protect_profit` or `cut_loss`, with no built-in value | 39 |
| ACC-6 | 11-04 | Every signed-in user may choose a brokerage plan for a run | 40 |
| ANA-9 | 11-04 | Five meanings in `metrics.json`: `edge_ratio`, `sqn`, `sharpe_lo`, the `mc_*` keys, `corr_vix_change` | 41 |
| VAL-4 | 11-04 | A replay is not a trial | 42 |
| VAL-5 | 11-04 | A trial that never traded has a Sharpe ratio of 0 and still counts | 43 |
| ANA-10 | 11-04 | `intraday_max_drawdown` is net of costs, from the 1-second path | 44 |
| SIM-9 | 11-04 | Each equity leg is charged on its own, never netted | 45 |
| CACHE-4 | 11-04 | A STOCKS transcode's target becomes 60 s and `registry_check`'s 15 s | 46 |
| VAL-6 | 11-04 | A family stays one strategy over one exact range and data mode, a known limit, to revisit after Stage B | 47 |
| VAL-7 | 11-05 | A tested trade still open at a window's end is dropped from that window, and the count shown | 48 |
| VAL-8 | 11-05 | A purge holds out everything entered at or after the first spanning trade's decision | 49 |
| VAL-9 | 11-05 | PBO keeps showing for a held strategy, marked unpurged, and CPCV reads unknown | 50 |
| ANA-11 | 11-05 | The four analytics of B7's plan are built before Stage B closes | 51 |
| ANA-12 | 11-05 | Greeks are calculated when needed and not stored | none |
| ANA-13 | 11-05 | P&L attribution is sticky-strike | 52 |
| PRJ-10 | 11-05 | A check may read the finished archive at any time; PRJ-6's hold on the app's jobs stands | none |

## Findings and open items

- **Questions:** none is open, and the next row is 53.
- **Reviews:** every milestone's review findings are fixed in commits its build log section names, but for what the limits list. ANA-11's seventh finding is the operator's: "Whether ANA-12 allows the report tables", under "For the operator".
- **Docs left as they stand:** two dated reports, [archive-survey](../../market_data/reports/2026-10-28/archive-survey.md) and [b2-store](../../market_data/reports/2026-11-04/b2-store.md), link the replay store's plan at its old path. A report is never rewritten.
- **`docs/code-checks.md` is frozen at `58b59d3`,** as RULES.md says, and the current record is `docs/records/checks.json`. RULES.md's "Check once" still names the Markdown file, and only the operator changes that.
- **The code-check record:** its measures are the sweep's. Its module prose is as each last close wrote it, with new files in its catch-all rows; the build log sections hold what each milestone built.

## CI

**Green on `52a2927`: run 42014206841, all eight jobs.** It ran the suites on a clean machine against its own Postgres, and built the three images, which the sweep does not. Rust 2,612 tests, lines 96.59%; Python 857, 97.91%; Vitest 998, lines 98.67%; Playwright 40 of 40; `cargo audit` no vulnerabilities over 360 crates, with `paste` unmaintained as before.

It took four runs. The first was the first CI on 639 commits, and each failure was real:

| run | head | created (IST) | conclusion | what it found |
| --- | --- | --- | --- | --- |
| 41989618084 | `7ff2834` | 13:16 | failure | The end-to-end job had no worker, so three journeys waited for an analysis that never came; coverage ran out of the runner's disk. Both in the workflow, fixed at `a034b29`. |
| 41993067758 | `ed9d119` | 13:45 | failure | **A real hang:** a child stopping early could deadlock at exit, Arrow's pool waiting on a thread parked after Python finalized, until its wall-clock limit, and the job then blamed the limit. 1 run in 25 on two CPUs here, 0 in 60 after `1f6ef2e`. Also a test's race, fixed at `3ec1406`. |
| 42000372249 | `dc91a3e` | 14:41 | failure | **A rounding case:** a series against itself gave an error of `nan` on that runner's CPU, so a comparison could show a difference of 0 with a blank interval and a p-value of 0.019. Fixed at `7561da7`. |
| 42014206841 | `52a2927` | 16:21 | **success** | All eight jobs. |

**What this says about the sweep:** it was green at `f1cace2` and these four were all there. Two are bugs a user could have met, and both hid behind timing or a CPU's rounding, which one machine and one run don't show. Landings run only their own track's tests, so CI on a clean machine is the check that found them. The code-check record now stands at `7561da7`, on CI's numbers.

## What to look at first

1. **CI's two real finds,** in the CI section: the exit hang and the rounding case. Both are fixed; read them as a sign of what one machine can't show, and of how little has yet run on real days at scale.
2. **The repo rate, which you will wire later.** Until a `risk_free_rates` row exists, attribution, the smile and a delta strike rule read unknown on a real run, a Sharpe ratio reads "of P&L", and attribution's real-day residual stays unmeasured.
3. **Costs.** Charges come from unverified seeded rows until you verify them (SIM-4). The first real lot refresh is also the first check of the broker file's shape, and needs HTTPS out to `images.dhan.co`.
4. **ANA-12's edge.** `tables/attribution_book.parquet` holds the book's Greeks and `tables/smile.parquet` the IVs inside a run's folder. Say whether that is what ANA-12 meant, and whether a failed or cancelled market read should lose its `view/`.
5. **The market data API on `beonedge`.** Its limits are measured on a synthetic day on `falcon`, and they fit only with the image's two allocator settings, which nothing enforces. Consider a run on the real day before a consumer connects.
6. **14 `ssp_test_*` databases dated 2026-11-04** remain on the shared test Postgres, older than the sweep, which left none. They were not dropped: say whether they go.

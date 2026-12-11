# The board: every open task, written for the cloud agent

**Status:** written 2026-12-11 from tally's records at `46b4a6a`, and kept current at each round (`docs/records/ledger.json`, `decisions.json`, `questions.json`). The cloud cannot reach tally, so this folder is the plan it builds from. The local session keeps it current at each landing.

## How the work flows (the operator, 2026-12-11)

1. The cloud agent works on the branch `claude/strategy-space-work` of `tamagami-hi/strategy_xspace`, starting from `main`. It takes the tasks below marked **cloud**, in the order of work, and pushes the branch.
2. When a task or a set of tasks is ready, it messages the local session. The message names:
   - the branch and its commits;
   - each task done;
   - the tests it added and how each failed before the change;
   - the checks it ran, with their numbers;
   - any questions it has.
3. The local session pulls the branch and runs the full local CI: Rust, Python, Vitest and every Playwright journey. It fixes anything broken. Where a task needs them, it also runs backtests on the server's market data. It records the tasks in tally and rebases the branch onto `main`. Then it lands the branch by fast-forward, and deploys on the operator's go.
4. `main` is never changed by the cloud agent. Nothing reaches `main` before local CI passes.

The operator follows the work on GitHub.

## How each round works (agreed with the operator, 2026-12-11)

1. The cloud agent builds forward on `claude/strategy-space-work` and pushes only that branch. It does each task on a local branch and merges it into this one; it never pushes a branch per task.
2. The operator tells the local session of a push. The local session runs the full local CI on the exact commit at the branch's tip: Rust, the Python worker, the dashboard with every journey, and the release scripts. Then it fast-forwards `main` to that commit, so the hashes stay the same. Commits pushed while a run is going wait for the next round.
3. Before each push, the cloud agent rebases its unpushed work onto `origin/main`. `main` moves between rounds with tally's records commits, these board updates, local fixes, and local work. Commits already on `main` drop out of the rebase by themselves.
4. A problem the CI finds is fixed in a separate commit on top. The cloud agent's commits are never amended.
5. The cloud agent never edits `docs/records/` or this folder. Questions and corrections to the plans go in its report.
6. **One live deploy, after everything has landed** (the operator, 2026-12-11), from a `main` that passed the full CI. Nothing goes live round by round.

After each round the local session replies with what was tested, what landed, any fixes, and "rebase onto `main` at <hash>". A branch the local session pushed is deleted from GitHub once its work is merged.

## Rounds so far

| Round | Tested | Landed on `main` | Fixes |
| --- | --- | --- | --- |
| 1 (Fri 11) | `d176a13` + `64b23db` | E3 T2 `aca8801`, E1 T1 `d176a13` | `64b23db`: every direct API call in a journey waits out the session's 429 |
| 2 (Fri 11) | the cloud's `7672580`, `8d59779` and `20f5141` and the local E2 T2, T9 and T1, rebased onto `main` (`cac544a`) | E4 T1 `be59a57`, E3 T8 `b9d2c2c`, E2 T4 `515601b`, E2 T2 `24935a8`, E2 T9 `bef4044`, E2 T1 `6ca6fb2` | none needed |

**Round 2's note:** the local session rebased the cloud's three commits itself, so they landed with new hashes. Rebase your branch onto `main`: your copies of them drop out, since their changes are already there.

## The rules (RULES.md binds; read it whole first, then CLAUDE.md)

| | Rule |
| --- | --- |
| 1 | No orders, ever. Nothing here places a trade. |
| 5 | Unknown stays unknown: no forward fill, no repaired value, and every unknown names its cause. |
| 6 | No look-ahead: nothing after the second (or frame) being worked is read. |
| 7 | No invented defaults: a value the code needs and the records don't hold becomes a question, never a guess. |
| 9 | Stored formats stay readable by the previous release (new fields optional, with defaults). |
| 10 | Open decisions are the operator's. Never decide one in code; write it as a question in your report. |
| 11 | No comments in source. |
| 12 | Tests first, in `tests/` (Rust), `ui/tests/` (Vitest), `ui/tests/e2e/` (Playwright journeys), `tests/python/` (the worker) or `tests/release/` (the release scripts). Each new test is seen failing before the change; a guard that passes before is seen failing with the code broken by hand. Never weaken or delete a failing test. Where a decision changes what an old test asserts, say so in the commit body. |
| 14 | Files under 400 lines (800 at most). |
| 15 | No `#[allow]`; every field wired. |
| 16 | One commit per task. The subject is `type(scope): what it does (DECISION, E? T?)`, and the body (up to about 250 words) is the log: what changed, the tests, the checks with numbers. Use the operator's identity only, with no attribution lines. |
| 21 | The docs describe the code by each milestone's close. |

Also:
- **Never edit `docs/records/`:** only tally writes it. A new question goes in your report, and the local session adds it to tally's questions board, which gives it the next row (121 at the time of writing). Answered so far here: Q-120, as SPEC-25.
- **The UI:** no `px` anywhere (UI-1, enforced by a test). Use the new look (UI-2): dark Terminal and light Studio, both checked at 1280 wide, and at 375 where a task says so. Pages keep still while they load (draw a page's body once its reads settle).
- **Data you cannot see:** the archive (tickvault's per-second files), the FYERS candles and the strategies under `.temp/` live only on the operator's machines. Build and test against the fixtures in `tests/fixtures/` (candle fixtures are in `tests/fixtures/candles/`, made by `generate.py`). The local session runs the real data.

## The checks to run before pushing

These are the same as `.github/workflows/ci.yml`. The local session runs them all again.

- **Rust:** `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`. The tests need Postgres and `SSP_TEST_DATABASE_URL` (README "Getting started"; each test makes its own database).
- **UI (in `ui/`):** `npm ci`, `npm run typecheck`, `npm test`, `npm run build`. Then the journeys, `npm run e2e`, which serve the built `ui/dist` and `target/debug/ssp-app`.
- **Worker (in `python/`):** `uv run --locked pytest ../tests/python`.
- **Release scripts:** the shell checks and `tests/release/*.sh`, as `ci.yml`'s last job runs them.

If a check cannot run in the cloud, say which in the report. The local session runs it.

## The order of work: everything left, as soon as possible

**The operator, 2026-12-11 15:40 IST:** the day-by-day spread to Mon 15 Dec was paced to the local session's usage limit. The cloud session now has its own weekly credit, so everything left is done together, as soon as possible, in the order below. Tasks with no "needs first" between them can be built in parallel.

**cloud:** the cloud agent builds it. **local:** it needs the server's data, the test stack, live or tally, so the local session does it. **round 2:** pushed, and being checked by the local CI now.

| # | Task | Who | Needs first | Status | Plan |
| --- | --- | --- | --- | --- | --- |
| 1 | E3 T2: the manual book | cloud | | landed `aca8801` | [e3](e3-simulator.md) |
| 2 | E1 T1: ohlc sweeps, walk-forwards and hold-outs | cloud | | landed `d176a13` | [e1](e1-candle-runs.md) |
| 3 | E4 T1: VWAP and IV on a candle day (ANA-38) | cloud | | landed `be59a57`: straddle VWAP and IV | [e4](e4-candle-par.md) |
| 4 | E3 T8: futures orders in the manual book | cloud | | landed `b9d2c2c`: archive days | [e3](e3-simulator.md) |
| 5 | E2 T4: the live candle mount | cloud | | landed `515601b` | [e2](e2-one-strategy.md) |
| 6 | E2 T2, T9, T1: SPEC-24, the 5-paise floor, their docs | local (built) | | landed `24935a8`, `bef4044`, `6ca6fb2` | [e2](e2-one-strategy.md) |
| 7 | E4 T6: the CE, PE, future and stock VWAP on a candle day (T1's rest) | cloud | | | [e4](e4-candle-par.md) |
| 8 | E3 T9: a candle day's futures from `1MIN/FUTURES`, counted in the memory budget (T8's rest) | cloud | | | [e3](e3-simulator.md) |
| 9 | E3 T3: payoff and Greeks | cloud | 1 | | [e3](e3-simulator.md) |
| 10 | E3 T4: the page, part one | cloud | 1 | | [e3](e3-simulator.md) |
| 11 | E3 T5: the page, part two | cloud | 9, 10 | | [e3](e3-simulator.md) |
| 12 | E3 T7: alerts (PRJ-14) | cloud | 10 | | [e3](e3-simulator.md) |
| 13 | E1 T2: candle timeframes beyond 1m (Q-116's meanwhile) | cloud | | | [e1](e1-candle-runs.md) |
| 14 | E1 T3: stock strategies on candles (Q-119's meanwhile) | cloud | | | [e1](e1-candle-runs.md) |
| 15 | E1 T4: BTST and positional holds on candles | cloud | | | [e1](e1-candle-runs.md) |
| 16 | E1 T5: the hybrid mode | cloud | 15 | | [e1](e1-candle-runs.md) |
| 17 | E4 T2: seconds or minutes in one catalogue (SRC-13) | cloud | | | [e4](e4-candle-par.md) |
| 18 | E4 T5: the calendar shows minutes and seconds (UI-16) | cloud | | | [e4](e4-candle-par.md) |
| 19 | E4 T3: security ids for candle instruments (SID-4) | cloud | | | [e4](e4-candle-par.md) |
| 20 | E5 T1: the Fibonacci ladder on every chart (UI-15, Q-117's meanwhile) | cloud | | | [e5](e5-ladder.md) |
| 21 | The closes: E1 T6, E3 T6, E4 T4, E5 T2 | cloud docs, local records | each milestone's tasks | | each plan |
| 22 | C2 T10: SPAN margin's measured run | local | after 15:45 IST on a trading day | | [c2](c2-margin.md) |
| 23 | E2 T3: the three strategies proven on the test stack | local | | | [e2](e2-one-strategy.md) |
| 24 | The one live deploy (E2 T6 and T7), with E2 T5's 2022 rows in its window | local | every row above landed, the full CI | | [e2](e2-one-strategy.md) |
| 25 | E2 T8: save the three strategies on live, and close E2 | local | 23, 24 | | [e2](e2-one-strategy.md) |
| 26 | E2 T10: `vwap()` and `straddle_vwap()` in ohlc runs (SPEC-25) | cloud | | | [e2](e2-one-strategy.md) |
| 27 | E2 T11: the VWAP gap report on the overlap days (SPEC-25) | local | 26 | | [e2](e2-one-strategy.md) |

## Answers to the cloud agent's questions (2026-12-11)

| # | Question | Answer |
| --- | --- | --- |
| 1 | May the cloud run `npm ci` to run the UI checks? | Yes (the operator). Run `npm run typecheck`, `npm test` and `npm run build`, and the journeys if they can run there. |
| 2 | Should candle replays read the futures folder? | Yes (PRJ-12). The server holds `1MIN/FUTURES/` (165,791 files on 2026-12-11). A futures order on a candle day fills at the minute's close from the day's file; a day with no file is refused, and the refusal says so. This is E3 T8's rest (order of work, row 8). |
| 3 | Should the candle VWAP refusal go, now that ANA-38 answers Q-97? | Yes, every refusal that cites Q-97: the server's (`candle_series.rs`) and the UI's (`usePaneIndicators.ts`, `NOT_ON_CANDLES`). |
| 4 | Is VWAP for straddles only the scope on candle days? | No. Every VWAP line UI-9 lists (a CE, a PE, a future, a stock, a straddle and the ATM straddle), and the three IV lines, worked from the minute bars and labelled so. A candle bar's volume is the minute's traded volume, so it is the weight directly. This is E4 T1's rest (row 7). |
| 5 | Is it fine that the replay's memory budget doesn't count the futures file? | Count it: the budget is a guard only if it counts every file the day holds. If that takes more than a small change, land without it and say so in the commit body. |
| 6 | On candle days, should futures be drawable on the chart so their VWAP shows? | Yes: a candle day offers what a per-second day offers (SRC-13), and D19 put the futures on the per-second replay's charts. Once E3 T9's reader opens the day's `1MIN/FUTURES` file, the chart's source picker offers the future, and its VWAP is drawn from the minute volume (UI-9, ANA-38). This is part of E4 T6, after or with E3 T9. |
| 7 | Should strategy runs on candles stop refusing `vwap()` too? | **Yes: SPEC-25**, the operator's answer to Q-120. Lift the refusal (`crates/ssp-core/src/expr/check/ohlc.rs:27`). Feed `vwap()` and `straddle_vwap()` from the minute bars with ANA-38's formula through the shared `view/vwap.rs` code. A minute's VWAP is seen only from its closing frame (s+60); the s+15, s+30 and s+45 frames see the previous minute's value (rule 6). Each candle run's basis says its VWAP was worked from minute candles. `docs/manual/expressions.md` says so. This is E2 T10 (row 26); the local session then measures the gap to the per-second VWAP (E2 T11, row 27). |
| 8 | Stocks never show minute data, because the candle files have no per-stock folders. Is that right? | No. The data is there, laid out two ways. **(a)** Each F&O stock has its own folders, `CHAIN/NSE/<SYMBOL>/` and `FUTURES/NSE/<SYMBOL>/` (145 NSE stocks; `FUTURES/BSE/` has 17). **(b)** Every stock's cash candles are in one file per day, `EQUITY/NSE/<YYYY>/<date>.bin.zst` (from 2018-02-28), one instrument per stock, and whether the file lists a stock is in its header (candles-plan, "A stock"). So a stock's minute days are the EQUITY days whose header lists it, plus its own folders. Read each EQUITY day's header once and keep the list of stocks per day; the candle-day registration of E4 T3 reads those files anyway. Never guess from the folder names. Until a day's list is read, that stock's minutes on that day are unknown, shown as unknown and not as absent (rule 5). This applies to E4 T2's catalogue and E4 T5's calendar. |

## Open questions (answers come from the operator through the local session)

| Row | Question | Meanwhile |
| --- | --- | --- |
| Q-116 | May a 5m (or other coarser) ohlc run build its bars from 1-minute candles where FYERS holds only `1MIN/`? (E1 T2) | A day without the asked timeframe's own file is left out and named; nothing is resampled |
| Q-117 | Should the chart ladder line carry the exit's ×1.02 offset, a factor the user sets, or none? (E5 T1) | Drawn at ×1.00, and the menu says so |
| Q-118 | Should a view's slippage percentage stop at SIM-23's 5-paise floor? (E2 T9) | It applies as before, with no floor |
| Q-119 | What minimum price applies on candles to stock options, stock futures and index futures? (E1 T3) | No floor for them |

## Where things are

| | Read |
| --- | --- |
| every name and module | `docs/plans/next/architecture.md` |
| the API | `docs/plans/next/http-api.md` |
| the dashboard | `docs/plans/next/dashboard.md` |
| the simulator, fills, candle runs | `docs/engine/next/simulator.md` (§2's ohlc row and "An OHLC run") |
| the expression language | `docs/manual/expressions.md`, `docs/engine/next/strategy-spec.md` |
| candles and the FYERS files | `docs/market_data/next/candles-plan.md`, `docs/market_data/reference/fyers-historical-data.md` |
| security ids | `docs/market_data/next/security-id-plan.md` |
| the option simulator | `docs/plans/next/option-simulator.md` |
| every decision, in full | `docs/records/decisions.json` (search the id) |

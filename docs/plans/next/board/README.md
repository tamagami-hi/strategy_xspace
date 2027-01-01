# The board: every open task, written for the cloud agent

**Status:** written 2026-12-11 from tally's records at `46b4a6a`, and kept current at each round (round 3 on 2026-12-13; E9 added on 2026-12-16 and landed the same day; the rows' states brought up to date on 2026-12-24, E31's among them; E32 to E34 added on 2026-12-25) (`docs/records/ledger.json`, `decisions.json`, `questions.json`). The cloud cannot reach tally, so this folder is the plan it builds from. The local session keeps it current at each landing.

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
| 3 (Sun 13) | the cloud's 44 commits to `edc52fb` (its own rounds 3 to 5), rebased onto `main` (`95d2326`); the first run (`all-cw3`) failed 11 journeys, the second (`all-cw3b`, on `aab5507`) 2; the UI stage and every journey ran again (`all-cw3c`) on `ce6305e` | E3 T3 `cc44e3f`, T4 `23c1afb`, T5 `59d7070`, T7 `4792437`, T9 `7eada1e`; E4 T2 `9c3137f`, T3 `93dc745`, T5 `2978341`, T6 `5e3a556`; E1 T2 `83ecb90`, T4 `da56250`; E2 T10 `f66dfcb`; E5 T1 `ddb38cf`; E1, E3 and E4's close docs; the analytics and CI review (`9a811d4` to `c216d53`) | `b17bc9e`: five journeys follow the round's renames, drops and catalogue; `f33d656`: the docs page's subtitle fits one line; `542c492`: the simulator journey plays on to the fixture day's next prices; `aab5507`: the home calendar reads seconds and minutes in one read, so the replay journey keeps D6's 32-read budget; `ce6305e`: the arriving and simulator journeys wait for what the fixture day can show |
| 4 (Sun 13) | the cloud's 17 fix commits to `46c1ea2` (F1 to F16, F18), taken onto round 3's `main` (its 44 copies of round 3 already there); `all-cw4` all green on `8e68664` | E4 T8 `2aa224a` (F1 to F7), E3 T10 `03b9361` (F8 to F10), E6 T4 `1d0addf` (F11 to F16), F18 `b204504` | F7 resolved onto the one-read calendar inside F7; `de8ce35`: a minutes-only index's days answer; `c505dc4`: the journey E4 T2 asked for (SENSEX, minutes only); `8e68664`: http-api's minute_days wording |
| 5 (Sun 13) | the cloud's 38 commits to `85f1d48` on `4106864` (rows 14, 16, 29 to 35 and the questions); the first run (`all-cw5`) failed one fixture test, the second (`all-cw5b`) all green on `4bfa7fb` | E1 T3 `7df64b6`, T5 `39038d7`, T7 `f15b258`, T8 `fb9e617`, T9 `e01fcef`, T10 `d197513`; E4 T7 `e98b159`; E3 T11 `15091b5`; E6 T7 `cb1fb2e`; by fast-forward, the cloud's hashes kept | `4bfa7fb`: the candle fixtures regenerated with Python 3.14 and tickvault (Q192) |
| 6 (Mon 14) | the cloud's 58 commits to `92af6b5` on `264879b` (rows 36 to 43 and the questions), rebased onto `main` (`32529a7`); the first run (`all-cw6`) failed 2 Rust tests, 6 fixture tests and 40 journeys, the second (`all-cw6b`, on `f5b24ae`) 4 journeys, which then passed (`journeys-cw6c`) on `b729988` | E1 T11 `96d45a7`, T12 `7b14772`, T13 `5f57f31`, T14 `74a4020`, T15 `031a1dd`; E3 T12 `570bc26`; E4 T9 `0285399`; E6 T5 `78eab38`, T8 `dcacfd8`; the closes' docs of E1, E3, E4, E5 and E6 | `0f57edd`: the hybrid seam's candle files generated (Q204); `f5b24ae`: the journeys' Dhan master lists a stock option, which the refresh now requires (40 journeys failed on its alert); `b729988`: four journeys follow SIM-28, ANA-39's automatic attribution and the master's new row |
| 7 (Mon 14) | the cloud's 11 commits to `0153816` on `ddd08a3` (row 44, J1 to J10, and its questions); `all-cw7` all green on `0153816`, 217 journeys | E1 T16 `b059d3d`, T17 `e441a6a`; E6 T9 `609bf15`; by fast-forward, the cloud's hashes kept | none needed |
| 8 (Mon 14) | the cloud's 15 analytics commits (R7) to `9b4fd5d` on `0153816`, rebased onto `main` (`e386c88`); `all-cw8` all green on `52f24e2`, 217 journeys | E7 T1 `f841ad5`, T2 `14219b2`, T3 `69a4e1b` | none needed; the review's findings are row 47, fixed locally |
| 9 (Mon 14) | the local fixes of rows 45 and 47 (two agents) and the cloud's copy of the review (`40ce00d`), on `main` (`88ee7f8`); `all-cw9` green but one fixture digest, then fixed (`4eacae6`) | E1 T18, E6 T10, E7 T4 | `4eacae6`: the metrics fixture's manifest names K4's slippage source |
| E9 (Wed 16) | the cloud's 15 commits to `45af5fe` on `8e0bbea`, rebased onto `main` (`bf204ea`, records only); the first run (`all-cw15`, on `a069538`) failed 2 Rust tests and 3 journeys, the second (`all-cw16`) all green on `c8309b4`, 4,471 Rust tests, 219 journeys; then the VPS checks (the summary is under row 52) | E9 T1 `926ffb3`, T2 `4e91365`, T3 `f25ae3d`, T4 `abd2263`, T5 `e3e7f54`, T6a `1629625`, T6b `90e6ed7`, T6c `ce6296a`, T7 `6b1f9bf`, T8 `a476687`, T9 `f1242bc`, T10 `487116b`, T11 `4182ee0`, the housekeeping list `a069538` | `2868adc`: `no_candle_reads` reopened mode-000 files for writing, which only root may, so it failed as a user; `c8309b4`: T10's memory panel held Admin → Storage wide (1,366 px at 1,280, 602 px at 375); it now sits in `WideTable` and an unknown's words wrap |
| 10 (Tue 15) | the cloud's 43 commits of row 48 to `594ba9e` on `8e53219`, by fast-forward; the first run (`all-cw10`) failed 1 Rust test, 1 Python test, 2 journeys and the release stage, the second (`all-cw10b`, on `7e3ad61`) all green, 217 journeys, but the Python memory-limit test, which fails as often on `main`'s worker (a child killed by signal 11 under its limit) | E8 T1 `7e3ad61`, T2 `2dae80c` | `2dae80c`: an exact multiple of the freeze quantity pays for its slices only; `479da62`: migration 0020's trigger names its schema, and the test stack's copy carries live ties (Q253); `7e3ad61`: the charges page's notes below its table, so the page keeps still |

**Round 2's note:** the local session rebased the cloud's three commits itself, so they landed with new hashes. Rebase your branch onto `main`: your copies of them drop out, since their changes are already there.

**Round 3's note:** the same: `main` had moved by the answers' three commits, so the 44 commits landed rebased, with new hashes. Rebase onto `main` and your copies drop out. Round 3's journeys failed where the unit tests could not see: renamed charts, a second table matching a name, a catalogue that grew, a subtitle that wrapped, a fixture day with no price for 50 minutes, and one read too many. Run the journeys a change touches (`tools/ci/local.sh --e2e`, or `npm run e2e` with the built app) or say in the report which were not run.

**Round 6's note:** round 6 changed no journey, and 44 failed: 40 on one alert (the refresh's new stock-option check against the journeys' master) and 4 on behaviour the round changed on purpose. Run the journeys a change touches before pushing, and update the ones that check what the round changes (`tools/ci/local.sh --e2e`, or `npm run e2e` with the built app).

## The rules (RULES.md binds; read it whole first, then CLAUDE.md)

| | Rule |
| --- | --- |
| 1 | No orders, ever. Nothing here places a trade. |
| 5 | Unknown stays unknown: no forward fill, no repaired value, and every unknown names its cause. |
| 6 | No look-ahead: nothing after the second (or frame) being worked is read. |
| 7 | No invented defaults: a value the code needs and the records don't hold becomes a question, never a guess. |
| 9 | Stored formats stay readable by the previous release (new fields optional, with defaults). **Set aside for E9 only** (REL-5, a fresh start): see [e9-keys](e9-keys/README.md). |
| 10 | Open decisions are the operator's. Never decide one in code; write it as a question in your report. |
| 11 | No comments in source. |
| 12 | Tests first, in `tests/` (Rust), `ui/tests/` (Vitest), `ui/tests/e2e/` (Playwright journeys), `tests/python/` (the worker) or `tests/release/` (the release scripts). Each new test is seen failing before the change; a guard that passes before is seen failing with the code broken by hand. Never weaken or delete a failing test. Where a decision changes what an old test asserts, say so in the commit body. |
| 14 | Files under 400 lines (800 at most). |
| 15 | No `#[allow]`; every field wired. |
| 16 | One commit per task. The subject is `type(scope): what it does (DECISION, E? T?)`, and the body (up to about 250 words) is the log: what changed, the tests, the checks with numbers. Use the operator's identity only, with no attribution lines. |
| 21 | The docs describe the code by each milestone's close. |

Also:
- **Never edit `docs/records/`:** only tally writes it. A new question goes in your report, and the local session adds it to tally's questions board, which gives it the next row (316 now). Answered so far: Q-120, as SPEC-25, and rows 116 to 174 in the answers of 2026-12-13.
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
| 7 | E4 T6: the CE, PE, future and stock VWAP on a candle day (T1's rest) | cloud | | landed `5e3a556`, `3d69ebc` | [e4](e4-candle-par.md) |
| 8 | E3 T9: a candle day's futures from `1MIN/FUTURES`, counted in the memory budget (T8's rest) | cloud | | landed `7eada1e`; the budget is counted, not enforced: F5 (row 28) | [e3](e3-simulator.md) |
| 9 | E3 T3: payoff and Greeks | cloud | 1 | landed `cc44e3f`, `fcad8d2`; F8, F9 (row 28) | [e3](e3-simulator.md) |
| 10 | E3 T4: the page, part one | cloud | 1 | landed `23c1afb` | [e3](e3-simulator.md) |
| 11 | E3 T5: the page, part two | cloud | 9, 10 | landed `59d7070`, journey fixed `542c492`, `ce6305e`; F10 (row 28) | [e3](e3-simulator.md) |
| 12 | E3 T7: alerts (PRJ-14) | cloud | 10 | landed `4792437`; the direction is the user's: PRJ-18 (row 34) | [e3](e3-simulator.md) |
| 13 | E1 T2: candle timeframes beyond 1m (Q-116's meanwhile) | cloud | | landed `83ecb90`; F3, F4 (row 28); bars from 1m: row 30 | [e1](e1-candle-runs.md) |
| 14 | E1 T3: stock strategies on candles: equity, futures and options, from the minute data each is held in (row 160, PRJ-17, SID-5, SIM-27) | cloud | 28 (F1, F2) | landed `7df64b6`; the rest: rows 38 (G1 to G3) and 39 (Q186 to Q189) | [e1](e1-candle-runs.md) |
| 15 | E1 T4: BTST and positional holds on candles | cloud | | landed `da56250`; settlement on the 30 closes: row 32 | [e1](e1-candle-runs.md) |
| 16 | E1 T5: the hybrid mode, one range across both sources (ENG-12 replaces ENG-4; PRJ-17) | cloud | 15, 29 | landed `39038d7`; the rest: rows 38 (G6, G7), 39 (Q200) and 40 (Q201) | [e1](e1-candle-runs.md) |
| 17 | E4 T2: seconds or minutes in one catalogue (SRC-13) | cloud | | landed `9c3137f`, `7540e8f`, `04e56ec`; F2, F7 (row 28) | [e4](e4-candle-par.md) |
| 18 | E4 T5: the calendar shows minutes and seconds (UI-16) | cloud | | landed `2978341`, one read `aab5507` | [e4](e4-candle-par.md) |
| 19 | E4 T3: security ids for candle instruments (SID-4) | cloud | | landed `93dc745`; F1 (row 28); SID-6, SID-7: row 33 | [e4](e4-candle-par.md) |
| 20 | E5 T1: the Fibonacci ladder on every chart (UI-15, Q-117's meanwhile) | cloud | | landed `ddb38cf`; the factor and colours: row 34 | [e5](e5-ladder.md) |
| 21 | The closes: E1 T6, E3 T6, E4 T4, E5 T2 | cloud docs, local records | each milestone's tasks | E1, E3 and E4's docs landed (`54b80e9`, `f0ffccb`, `8412f4a`), each closed again when its new rows land; all four closed: E1 `6baa0320`, E3 `38cab347`, E4 `8b3795f0`, E5 `4257abf0` | each plan |
| 22 | C2 T10: SPAN margin's measured run | local | after 15:45 IST on a trading day | landed 2026-12-24, example A's margin known on 74 of its 76 days ([report](../../../engine/reports/2026-12-24/c2-margin-run.md)); the comparison with a broker's calculator and the gate are the operator's | [c2](c2-margin.md) |
| 23 | E2 T3: the three strategies proven on the test stack | local | | landed 2026-12-23, all nine pairs of runs identical ([report](../../../engine/reports/2026-12-23/e2-t3-one-form.md)) | [e2](e2-one-strategy.md) |
| 24 | The one live deploy (E2 T6 and T7), with E2 T5's 2022 rows in its window | local | every row above landed, the full CI | landed: live since 2026-12-17, now release 1.10.0 (`8a0afcef`). The rows ENG-11 asks for were entered on 2026-12-18, from 2018-10-01 instead of 2022, unverified and naming the test stack; read on 2026-12-23, a NIFTY candle run on live from 2019-02-15 to 2026-12-02 has charges on all 3,944 of its fills | [e2](e2-one-strategy.md) |
| 25 | E2 T8: save the three strategies on live, and close E2 | local | 23, 24 | dropped by the operator, 2026-12-24 (PRJ-27) | [e2](e2-one-strategy.md) |
| 26 | E2 T10: `vwap()` and `straddle_vwap()` in ohlc runs (SPEC-25) | cloud | | landed `f66dfcb`; F6 (row 28); `vwap(bar())`: row 31 | [e2](e2-one-strategy.md) |
| 27 | E2 T11: the VWAP gap report on the overlap days (SPEC-25) | local | 26 | landed `5d962070` ([report](../../../engine/reports/2026-12-15/e2-t11-vwap-gap.md)) | [e2](e2-one-strategy.md) |
| 28 | The local review's fixes F1 to F18, first | cloud | | landed in round 4 (F17 needed no change, F19 was local) | [answers](../../../engine/reports/2026-12-13/answers.md), "Fixes" |
| 29 | E1 T10: the data choice in run setup, sweep setup and the hold-out form: seconds, minutes with the timeframe, or both side by side (PRJ-17, UI-17, row 174) | cloud | 28 | landed `d197513`; G1, G6 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 30 | E1 T7: 3m to 60m bars built from the 1-minute candles where no own file exists, labelled derived, a short last bar flagged (BAR-8, Q-116, row 164) | cloud | | landed `f15b258`; G10 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 31 | E1 T8: `bar()` and `vwap(bar())` on candles (SPEC-26, Q-159) | cloud | 30 | landed `fb9e617`; G11 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 32 | E1 T9: candle settlement on the 30 one-minute closes, a view's slippage at the floor, every option's 5-paise floor (SIM-25, SIM-26, SIM-27) | cloud | | landed `e01fcef`; G10, G11, G13 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 33 | E4 T7: ids follow the candles: `registry_check` after the candle root changes, ohlc runs name registry ids, the rollback note (SID-6, SID-7, rows 170 to 172); the measured registration (row 169) | cloud; row 169 local | 28 (F1) | landed `e98b159`; G4, G12; row 169 local | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 34 | E3 T11: the simulator's answers: an alert's direction (PRJ-18), the ladder's factor and colours (UI-18, UI-20), the Greeks' basis (UI-19), Q121 to Q130 | cloud | 28 (F8 to F10) | landed `15091b5`; G5, G12 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 35 | E6 T7: the worker's answers, Q137 to Q158, with ANA-40's event-day table | cloud | 28 (F11 to F17) | landed `cb1fb2e`; G8, G9, G12 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 36 | E6 T5: Greek attribution in every run (ANA-39) | cloud | every cloud row above | landed: E6 T5 `78eab38`; the future and equity legs on a candle day (J8) left to E6 T9 | [answers](../../../engine/reports/2026-12-13/answers.md) |
| 37 | E5 T2, and the closes again for E1, E3, E4 and E6 | cloud docs, local records | each milestone's rows | docs landed (`7380126`, `674b04e`, `91df6fc`, `5c74ba2`, `ec91bbe`); the closes' records are written, E4's the last on 2026-12-24 | each plan |
| 38 | Round 5's review fixes G1 to G13, first (G13 restates SIM-27: an option sale floors at its own contract's tick, 1 or 5 paise) | cloud | | landed across E1 T11 to T13, E3 T12, E4 T9 and E6 T8; G13 then restated again by H6 | [round-5 answers](../../../engine/reports/2026-12-13/round-5-answers.md), "Fixes" |
| 39 | The round-5 answers' work: Q176 (the server's risk/reward read), Q178 (ANA-41: the ATM IV at each entry), Q179 (a per-second view's floor), Q182 and Q183 (G11), Q186 (stock-option lots from Dhan and charges), Q187 to Q190 (a stock as an index, overnight options, `candle_fills`, the per-second refusal), Q193 (G5), Q199 (G6), Q200 (memory restarts at a change of source), Q205 (G8), Q206 (the copy script) | cloud | 38 | landed: E1 T11 (Q186 to Q190), E3 T12 (Q176), E6 T8 (Q178, Q206); Q186's rows held back by ENG-13 (J1) | [round-5 answers](../../../engine/reports/2026-12-13/round-5-answers.md) |
| 40 | Q201: a stock strategy, and hybrid sweeps, walk-forwards and hold-outs | cloud | 38, 39 | landed: E1 T14 `74a4020`; J6 (http-api's hold-out wording) left to E1 T16 | [round-5 answers](../../../engine/reports/2026-12-13/round-5-answers.md) |
| 41 | Q204's candle fixture next to an archive day (the cloud writes its day spec and tests; the local session generates the files); Q184's key form for BAJAJ-AUTO, GVT&D, M&M and NAM-INDIA (local) | cloud, then local | | the spec landed (`7e07a85`), the files generated locally (`0f57edd`); Q184's key form answered as SID-10 (E4 T10 `b3019b3b`) and built in E9 T6c | [round-5 answers](../../../engine/reports/2026-12-13/round-5-answers.md) |
| 42 | Round 6's answers' fixes: H1 with row 36 (ANA-39 restated: the attribution worked once per run and read by its adjustments, a candle day's from the 1MIN files whatever the timeframe), H2 (attribution leaves Another analysis), H4 (an index day's `futures`), H5 (an unregistered day named on the page), H6 (SIM-27 restated: the floor's order, 1 paisa last) | cloud | 36 for H1 | landed: H1, H2 with E6 T5; H4, H5 with E4 T9; H6 with E1 T13 | [round-6 answers](../../../engine/reports/2026-12-13/round-6-answers.md) |
| 43 | H3: a replay follows a strategy on a candle day by that day's minutes run's rules, labelled as minute data (SIM-28) | cloud | 38 | landed: E1 T15 `031a1dd`; a stock strategy, a hybrid run's day and the DTE event (J9, J10) left to E1 T17 | [round-6 answers](../../../engine/reports/2026-12-13/round-6-answers.md) |
| 44 | Round 6's second answers' fixes: J1 (ENG-13: no `stock_option` row in migration 0018; the rows entered after the health gate), J2 (SIM-6 restated: a stock option in the money settles by delivery, STT 0.1% each side), J3 (NSE's imports read stock options), J4 (a stock's VWAP from its EQUITY minutes), J5 (India VIX from its own file whatever the origin), J6 (http-api.md: a hold-out's spend purges nothing), J7 to J10 (Q221 to Q225: the residual stays as built, a future or equity leg's attribution from its own minute file, the candle replay for a stock strategy and from a hybrid run's day, the DTE event in the replay) | cloud; the seed step and NSE's STT circular local | 39 | landed (round 7): J1 `b059d3d`, J2 `796b8d6`, J3 `c662195`, J4 `36e36fd`, J5 `b4960eb`, J6 `542a818`, J7 `5f65a4d`, J8 `609bf15`, J9 `e441a6a`, J10 `dcd49ec` | [round-6 answers 2](../../../engine/reports/2026-12-14/round-6-answers-2.md) |
| 45 | Row 44's answers' fixes: K1 (the seed step re-reads every stored NSE file once), K2 (SIM-6 restated: a stock future held to expiry charged as a delivery), K3 (a missing India VIX minute is unknown, no forward fill), K4 (an option's kind by the exchange classifier in the holding and margin), K5 (`POST /replays` takes an optional `run_id`; the date checked against the run's days), K6 (`sim/settle.rs` under 400 lines) | cloud | | landed (local): K1 `13cab3d`, K2 `9d061c6`, K3 `13d0b2b`, K4 `801611f` and `e997515` (a trade's kind from its run, the class), K5 `93fc82b`, K6 `d32717a` | [row-44 answers](../../../engine/reports/2026-12-14/row-44-answers.md) |
| 46 | The second analytics review of 2026-12-14 (the cloud's R7): R7-R1 to R7-R3, R7-F1 to R7-F4, R7-A1 to R7-A6 (tally E7) | cloud | | landed (round 8): E7 T1 `f841ad5`, T2 `14219b2`, T3 `69a4e1b` | [round-7 answers](../../../engine/reports/2026-12-14/round-7-answers.md) |
| 47 | The local review's fixes L1 to L8 (the added legs' net P&L named, the trading clock up to each entry, the duplicate Calmar dropped, the edge windows by exit day, "no level fired", lots from each leg's own entry fill, `analysisLabels.ts` under 400 lines, the docs), then ANA-42's holding-on counterfactual (a market read for the stopped leg) | local (L1 to L8), then whoever the next message names (ANA-42) | 46 | L1 to L8 landed (local): `83b5cdb` to `884a732`; ANA-42's counterfactual landed: E7 T6 `060855af`, with T7 `a5b63202` | [round-7 answers](../../../engine/reports/2026-12-14/round-7-answers.md) |
| 48 | The Rust audit of 2026-12-14 (tally E8): its fix round, and its answers' work: a trading-session DTE (SPEC-27), crossings over a gap from the last fully known pair (SPEC-28), freeze-quantity slices charged per order (SIM-29, C2's freeze table), the manual book's charges as an option (PRJ-19) | cloud | 45, 47 | landed (round 10): T1 `57f0e94` to `4612c31` with `479da62`, `7e3ad61`; T2 `a2aa434`, `e46dc78`, `50d1d7e`, `cdccaff`, `329c2d6`, `7a9801b`, `21f96e8` with `2dae80c`; the audit's item 5 is row 50 (Q249 answered) | [rust-audit answers](../../../engine/reports/2026-12-14/rust-audit-answers.md), [row-48 questions](../../../engine/reports/2026-12-14/row-48-questions.md) |
| 49 | Round 10's review findings (tally E8 T4): N1 a stored run read by the reader alone, so a rule added later never breaks an old run's positions or adjustments, and a new run or replay attach of a saved version that no longer validates refused with its issues (422, not 500); N2 the replay's `options_held` and `held_legs` read the book as of the second (RA-R1's class, rule 6); N3 a kept key repeats only an answer that booked; N5 a test that a crossing never fires across a day boundary (SPEC-28); N6 `crossed_label`'s words, `note_crossed` under every fill model, `session_dte`'s covered years; and a child killed by signal 11 under its address-space limit named as the memory limit (D4) | cloud | 48 | landed (round 11): T4 `35a4507`, `0b8ecca`, `2197816`, `a114886`, `35e08a2` with `dd332c4` | [round-10 review](../../../engine/reports/2026-12-15/round-10-review.md) |
| 50 | Row 48's answers (tally E8 T5; Q249 to Q275, all answered 2026-12-15): ATM unknown when the spot is more than half a strike gap beyond the outermost listed strike, with the audit's item 5 and its 19 fixtures (SPEC-29); an untraded contract's LTP unknown to breakouts and conditions, and a cancelled entry's exit reason `entry_cancelled`, counted toward `max_entries` (SPEC-30); session DTE for a positional `entry_dte` and `exit_dte` and the DTE columns, full weekend sessions counted and part sessions such as Muhurat not (SPEC-31); freeze quantities filled by the lot import from NSE's contract file, and an equity leg charged as one order, not a floor (SIM-30); a decision frame older than 5 s unknown on per-second runs, each held decision counted and named (SIM-31); a position with a pending priced exit kept in the overall MTM (SIM-32); the candle path adverse first per leg, and percentage slippage on the tick (SIM-33); the manual book's warning on a price over 5 s old, and an import clearing its order keys (PRJ-20); the Days tab's marks for crossings over a gap, and the builder's words on the entry wait beside `unfilled_entry_cancel_seconds` (UI-21) | cloud | 49 | landed (round 11): T5 `1f47d2d` to `363c4a3` with `a8344d9`; the questions they met are rows 276 to 304 (`ce9cb9d`), answered in row 51 | [row-48 answers](../../../engine/reports/2026-12-15/row-48-answers.md) |
| 51 | Rows 49 and 50's answers (tally E8 T6 to T15; Q276 to Q306, all answered 2026-12-15), built locally at the operator's word: round 11's local fixes (the freeze pass waits for a listed file, a signal end names the child's last line); an exit order after a seek back refused (PRJ-21); crossings on daily bars across sessions (SPEC-32); a cancelled entry stored as signal and shown as entry cancelled (SPEC-34); every untraded contract unknown, futures, stocks and straddles (SPEC-33); a stale India VIX frame holds a decision, candle runs write no held_decisions (SIM-34); a candle minute's VWAP price its close (SIM-36); an entry walks its bar adversely (SIM-37); one session calendar and the worker's session DTE (SPEC-35); each fill's tick from NSE's BidIntrvl, per-second sale floors and the view's fill ticks for cost_sensitivity (SIM-35) | local | 50 | landed (round 11, local): T6 `39781a2`, `84d9a8a`; T7 `f23d085`; T8 `13a24a5`; T9 `507a20a`; T10 `fc7c770`; T11 `852df11`; T12 `4a9b8aa`; T13 `cc61a8d` with `4d6aaea`; T14 `be5573e`; T15 `f1ce7b5` | [row-49-50 answers](../../../engine/reports/2026-12-15/row-49-50-answers.md) |
| 52 | **E9: keys, not ids, the global registry retired** (SID-8, SID-9, SID-10, REL-5; the operator, 2026-12-15 and 16). Everything the cloud builds now, in one round: T1 to T11 in [the plan](e9-keys/README.md)'s order, one commit per task, **one push at the end**. The feed plan the cloud was given before is dropped for now: the feed is rebuilt by key in E9 T7 | cloud; the CI, the VPS checks and the close local | every row above | landed: T1 to T11 and the bug-fix round (T13 `d6ded8fb`, T14 `60713d62`) 2026-12-16; T12, the close, `a83f580d` 2026-12-24 | [e9-keys](e9-keys/README.md) |
| 53 | **E27: read each file once, and reuse work across similar runs** (ENG-14 lifts the engine freeze for it; the operator, 2026-12-22). T1 to T21 in [the plan](e27-read-once/README.md)'s order, one commit per task, every result byte-identical; T22 to T27 only when the re-measure before them asks for them; T28 the close | cloud; T0 (the M0 baseline), each re-measure, the CI and the close's records local | T0 before T2 | T1 to T21 and T28 landed 2026-12-23, every result identical to 1.5.0's ([report](../../../engine/reports/2026-12-23/e27-read-once.md)), live as 1.6.0. T23 landed 2026-12-24 (`0d7cffdd`, `088e10d1`, `a27680a3`, `f7cf85d1`), 413 trials byte-identical ([report](../../../engine/reports/2026-12-24/e27-t23-hybrid.md)), live in 1.7.0. T22 and T24 to T27 are not built: the re-measure found none worth building now ([report](../../../engine/reports/2026-12-24/e27-only-if-measured.md)) | [e27-read-once](e27-read-once/README.md) |
| 54 | **E28: an MCP server, so Claude can read StrategySpace** (the operator, 2026-12-21 and 23). T1 to T10 in [the plan](e28-mcp/README.md)'s order, one commit per task, **one push at the end**. Read only: W1 to W4, the tools that change something, wait for the operator's answer to its decision 1. No engine change | cloud; T11 the CI and the test stack, T12 live with the operator, T13 the close local | row 53 | T1 to T10 landed 2026-12-24 (`29fae2ce` to `a78ce70a`); T11, the CI and the trial on the test stack ([report](../../../engine/reports/2026-12-24/e28-mcp-test-stack.md)), and the fixes of what it found (`574a96a2` to `ad8ce3c3`) the same day. On live since 1.7.0, closed. Its first patch, on the operator's answers of the same day, is E31's T7 to T9 (PRJ-26). Open: T12, Cloudflare and the first real connection, later and with the operator; T13 the close; W1 to W4; no real Claude Code session has asked it a question yet. Its five decisions are answered as recommended (PRJ-24, ACC-8) | [e28-mcp](e28-mcp/README.md) |
| 55 | **E29: the market data API serves the candles, and goes live** (the operator, 2026-12-15 and 23: history only, everything under `DATA_DOWNLOADER`). T1 to T12 in [the plan](e29-feed/README.md)'s order, one commit per task, **one push at the end**. T5 adds one file beside the engine's candle readers, which no run calls (ENG-15) | cloud; T13 the CI and the measurements, T14 live with the operator, T15 the close local | row 54 | T1 to T12 landed 2026-12-24 (`c5e7c0d6` to `5173fe60`, the review's fixes `2857b053` to `654e508c`); T13, the CI and the check over the server's real files, the same day ([report](../../../market_data/reports/2026-12-24/e29-feed.md)). On live since 1.7.0, closed. The first program is the operator's own research scripts, and only programs the operator alone uses may connect (FEED-6); the reason a stock has no strike near the money before a split is E31's T12. Open: T14, Cloudflare and that first program, later and with the operator; T15 the close | [e29-feed](e29-feed/README.md) |
| 56 | E15: the market data inventory audited again | local | the operator's ask, or row 55's close | open; E29's [data.md](e29-feed/data.md) holds the re-check as far as the feed needs it, and E29 T15 closes this row with it | [e29-feed](e29-feed/README.md) |
| 57 | E18 T2: the indices found only in the candle files, listed as spot-only underlyings (SRC-18) | not decided | a builder that takes a spot-only underlying | open; not started, those indices stay left out and the scan names each | SRC-18 |
| 58 | E26 T2, T4: FYERS' 1-minute candles from 3 December, and MCX since 2018 (SRC-22) | local | the operator's FYERS sign-in, each day | open; the downloader is built (T1 `55cfaa27`, T3 `ce5edf28`) and running; the days are then checked and the MCX answers counted. The stocks' minute files reach 23 December; their option chains of the 22nd and 23rd were still missing at 16:47 on the 24th ([report](../../../engine/reports/2026-12-24/e31-day-files-and-rows.md)) | [fyers-historical-data](../../../market_data/reference/fyers-historical-data.md) |
| 59 | E30: what the closing real-data runs found | local | | T1 `b45a6b94`, T3 `e3c104c8`, T4 `72b2e799` and T5 landed 2026-12-24, live in 1.7.0. T2, the stock option rows, entered on live the same day, equal to the test stack's ([report](../../../engine/reports/2026-12-24/e31-day-files-and-rows.md)). T6, a long run's equity curve sent at the size its chart shows (ANA-44), `ea3fffdc` with `07d1604b`, in release 1.8.0 | [e8-run-kinds](../../../engine/reports/2026-12-24/e8-run-kinds.md) |
| 60 | **E31: the operator's answers of 2026-12-24, built** (ENG-18 to ENG-23, VAL-11, ANA-44, SRC-23, SRC-24, FEED-6, PRJ-25 to PRJ-27, UI-25), T1 to T29, [below](#e31-task-by-task) | local | the operator's confirmation of TECHM and BOSCHLTD on live | 27 of 29 done 2026-12-24 (`15a32b81` to `5a9d7f80`), in release 1.8.0. Open: T15 in part, T17 | [stage E](../../../reports/2026-12-24/stage-e.md) |
| 61 | **E32: every raw download has its `.bin.zst`** (SRC-27, SRC-29; the operator, 2026-12-25), T1 to T10 | local | | done and in place on the server 2026-12-25 ([the whole runs](../../../market_data/reports/2026-12-25/whole-conversion.md)). The stocks that left F&O are still downloading; the queue writes their day files as they end | [e32-raw-to-bin](e32-raw-to-bin.md) |
| 62 | **E33: the operator's answers of 2026-12-25, built** (ENG-24 to ENG-26, VAL-12 to VAL-15, UI-26, UI-27), T1 to T16, [below](#e33-task-by-task) | local | nothing | landed: live since 2026-12-25 in release 1.10.0 (`8a0afcef`), T1 to T16 (`257011ea` to `1a91579f`). T8 tried them on the server's real data the same day ([report](../../../engine/reports/2026-12-25/e33-test-stack.md)). SIM-40's older lot sizes are on live since the same evening | this file |
| 63 | **E34: what-if, the market simulated from any minute of a past day** (the operator, 2026-12-25 and 26; ENG-27, ENG-30, ENG-31, UI-29, UI-30), T1 to T107, [the plan](e34-what-if/README.md) | local | nothing | The engine, the page and the running day are built and on the test stack, 100 of the ledger's 110 tasks on 2027-01-01; in no release. Open: the build checked whole and held against the research (T38, T39, T67), the free days and gate A (T12, T13), gate B (T21), gate C (T22), the test stack and live as 2.0.0 (T33, T35, T36) | [e34-what-if](e34-what-if/README.md) |
| 64 | **E35: a run's results in six tabs, in plain words**, T1 to T3 | cloud, then local | nothing | landed: live since 2026-12-26 in release 1.11.0 (`ae4bec2f`), T1 to T3 (`0907a3e6` to `eb5d292e`), read beside the old page on seven real runs | [the report](../../../reports/2026-12-26/e35-run-result.md) |
| 65 | **E36: stocks tested from 2018, and three answers of 2026-12-25** (ENG-28, ENG-29, SIM-41, SIM-42, UI-28, UI-29, UI-31), T1 to T11, [the split plan](e36-split-scale.md) | local | nothing | landed: live since 2026-12-26 in release 1.12.0 (`28514724`), `b1d69971` to `e391d6f6`; tried on real data the same day. The admin's rows for seven rights issues and demergers, with 66 older lots, are on live since 10:34 | [the report](../../../engine/reports/2026-12-26/e36-stocks-from-2018.md) |

### E31, task by task

| Task | What | Commits, or what it waits for |
| --- | --- | --- |
| T1 | a held option with no price at its exit spoils its own cycle only (ENG-18, A) | `b4431f21`, `7a171808`, `955b90e3`; its meeting with T14 and E30 T6 `eb032fd4` |
| T2 | a stock's hybrid run takes a day with no cash candle from the archive (ENG-18, B) | `15a32b81` |
| T3 | a stock option's IV and Greeks worked out (ENG-18, C) | `37e4da81` |
| T4 | a future has no lowest sale price on candles (ENG-18, D) | `8c110cf8`, `044e1ef1` |
| T5 | a stock strategy with no option leg enters where its condition became true (ENG-18, E) | `523b5040`, `044e1ef1` |
| T6 | a walk-forward's windows take the days built from minutes (ENG-18, F) | `08e41992` |
| T7 | an index's first list of market days after a restart opens no unchanged file (PRJ-26) | `22bda232`, `07b10cf8` |
| T8 | the audit log keeps no busy call and names refused connections (PRJ-26) | `86666d1a`, `07b10cf8` |
| T9 | a past day's bars from the candle files (PRJ-26) | `0d27520d`, `07b10cf8` |
| T10 | a spent hold-out's dates cannot be locked again (VAL-11) | `5a7989bf` |
| T11 | impossible daily bars built from minutes left out and named (SRC-23) | `10cf6737`; run on the server ([report](../../../engine/reports/2026-12-24/e31-day-files-and-rows.md)) |
| T12 | the market data API says why a stock's near strikes are missing before a split (FEED-6) | `4aca4cba` |
| T13 | what a run does on a stock's candles across a split, checked | [the report](../../../engine/reports/2026-12-24/stock-splits.md); its answer is T28 |
| T14 | a run reads only the data its settings name, and names the days it left (PRJ-25) | `cc2b41b1`, `07d1604b`, `1083757f`, `38c7eff1` |
| T15 | the leftovers removed (PRJ-27) | the setting `SSP_MAX_EVENTS_PER_RUN` `e68af2ff`; **open:** two folders on the server and the branch `archive/d75-capacity` |
| T16 | the questions to Claude's server asked again by a stand-in (PRJ-26) | done 2026-12-24: ten questions of ten ([report](../../../engine/reports/2026-12-24/e31-test-stack.md)) |
| T17 | the close | **open** |
| T18 | a stop on the underlying works on a stock's cash and future legs (ENG-19) | `a81de9e5`, `3405b253`, `72453edb`, `4b618b8a` |
| T19 | a condition on `spot` works in a stock strategy of futures alone, on candles (ENG-19) | `9debc524` |
| T20 | seconds first, a refused `STOCKS` day runs on candles (ENG-19) | `0d876112`, `72453edb`, `60360217` |
| T21 | the setups count candle days as the run does (ENG-19) | `9a1d0bdc` |
| T22 | a FYERS process holds only the log lines it needs | `b9e76588`, `07d1604b` |
| T23 | the replay's MTM chart fills its profit side | `edc8fb48`, `2c8624b7`, `68a7daee`, `8b0df87e` |
| T24 | a stop on the underlying works in an index strategy of futures alone, per second (ENG-20) | `31880c35` |
| T25 | a stock option strategy enters on a breakout of its spot, on candles (ENG-20) | `d17c3aa9` |
| T26 | the five gaps of the check of every underlying-price rule closed (ENG-21), and `pcr()` and `iv_rank()` for futures alone (ENG-22) | `1c6569dd`, `3e32d5d3`, `3697da50`, `768bb157`, `fcd54c67`, `594ccd06`; the check's table `5a9d7f80` |
| T27 | dates chosen by year, from the weekly expiries by default (UI-25) | `ae72ecf3`, `aa21a976`, live in 1.9.0 |
| T28 | a table of splits keeps a stock's test off prices of two scales (ENG-23) | `02af1c34` to `db6a2a6a`, live in 1.9.0 ([on real data](../../../engine/reports/2026-12-24/e31-splits-test-stack.md)) |
| T29 | the index option chains before 2026-09-01 leave the archive (SRC-24) | done 2026-12-24: the operator moved the 146 files, and the days' at-the-money IV was blanked on both stacks |

### E33, task by task

| Task | What | Commit |
| --- | --- | --- |
| T1 | a leg whose stop, target or trail on the underlying is reached in a minute without a price for the leg closes at its next known price, and an event says so (ENG-24) | `0800ed6d` |
| T2 | a held day with no closing mark, priced later, is left out by name (ENG-25) | `e7b37c13` |
| T3 | a holding entered again on its exit morning keeps its entry VIX (ENG-25) | `f1e3a218` |
| T4 | a true disk error fails an index's run as it fails a stock's (ENG-25) | `d7e40278` |
| T5 | a daily bar priced 0 is unknown (ENG-25) | `9cf26b6a` |
| T6 | a copy cannot lock hold-out dates its original spent (VAL-12, migration 0028) | `257011ea` |
| T7 | every underlying's dates start on its chain's first day (UI-26) | `e0bd0088` |
| T8 | on real data on the test stack, then the close | done 2026-12-25 ([report](../../../engine/reports/2026-12-25/e33-test-stack.md)) |
| T9 | a trail on the underlying follows it while the leg has no price (ENG-26) | `4d3c7065` |
| T10 | a traded day with no closing mark counts with the next marked day (ENG-26) | `b3faa630` |
| T11 | the option simulator judges a rule on the underlying where the leg has no price (ENG-26) | `5319b72b` |
| T12 | dates a copy spends are spent for the same user's whole family of copies (VAL-13, migration 0029) | `7a1a1999` |
| T13 | a copy cannot run over dates its original locked (VAL-14) | `4afd37a2` |
| T14 | a lock on any strategy of a user's family of copies holds the whole family (VAL-15) | `ad27335a` |
| T15 | the setups say before Start that the dates touch a lock (UI-27) | `3a1b087d` |
| T16 | a suggested start date is one the run can start from: found by T8 ([on real data](../../../engine/reports/2026-12-25/e33-test-stack.md)) | `1e9c2896` |

**E9 came first,** and the one live deploy (row 24) followed it on 2026-12-17 as a fresh start (REL-5).

**E9 landed on 2026-12-16** (T1 to T11 on `main`, `926ffb3` to `c8309b4`; T12, the close, on 2026-12-24). On the test stack (`0.1.1-dev.1809`):
- **The fresh start** took 11 s: 1,611 runs, 9 sweeps, 2,213 analyses and 4,504 jobs went; the user, 882 strategies, 1,119 versions, 1,604 trial-ledger rows and the admin tables stayed. No saved version held key text or a `security_id` (KQ24 there; live is counted before its upgrade).
- **The first `market_scan`** took 21 min 52 s, where registration took over 2 h: 582 chain and 190 matrix days, 2,170 EQUITY records, 832,905 candle files listed by name, none refused.
- **Memory:** the app's anonymous memory peaked at 247 MiB in the scan, 544 MiB in a run, and rests at 291 MiB, against 2,100 and 1,862 MiB under the registry.
- **Old against new:** 6 per-second and 2 candle documents (straddle-jump, spike put+call, live straddle v3 on NIFTY and SENSEX, held3, held3's trail; 1,153 candle days the longest) equal 1787's figure by figure: every fill, trade, event, daily row, equity sample and metric, each old id mapped to its key, but `ssp_schema`.
- **Speed** is unchanged through the app (held3, 18 days: 311.6 s against 304 to 310 s); `check run` alone pays its in-process scan, about 0.8 s a day.
- **The feed** answers by key within its 256 MiB, and `security_id` is refused; the app's key lookups, listings and series answer by key.

**The bug-fix round** landed the same day, items 1 and 2 as E9 T13 (`d6ded8fb`) and T14 (`60713d62`). It was asked as:
1. **A named VIX opens days cold** (your question 1, confirmed): straddle-jump with `vix("BANKNIFTY") > 0` on each side opened 16 of NIFTY's 18 days from 17 Nov to 12 Dec cold, every day from the third, and took 159.6 s against 134.8 s; its figures were unchanged. Make the named VIX's clock read the next day ahead as the main clock does, with a test over three or more days of another index's chain (add the fixture days it needs) that sees `days_opened_cold` 0, its control the bug.
2. **Tests that depend on the user they run as** (rule 17, a class): `no_candle_reads` failed as a user (fixed in `2868adc`); `candles::calendar`, `candles::path_source` and the app's `market_candle_days` fail as root, which is how you run them. Make each hold under both, as `2868adc` does (no `unsafe`), and say in the report that you ran them.
3. **Run the journeys a change touches before pushing** (round 3's note): T10's panel broke three, which only the journeys see.

## Answers of 2026-12-13

Rows 49 and 50's questions, rows 276 to 306, are answered in [row-49-50 answers](../../../engine/reports/2026-12-15/row-49-50-answers.md), every row by the operator: SPEC-32 to SPEC-35, SIM-34 to SIM-37 and PRJ-21. Row 51 above names the work, built locally.

Row 48's questions, rows 249 to 275, are answered in [row-48 answers](../../../engine/reports/2026-12-15/row-48-answers.md), every row by the operator: SPEC-29 to SPEC-31, SIM-30 to SIM-33, PRJ-20 and UI-21. Row 50 above names the work.

The Rust audit's questions, rows 244 to 248, are answered in [rust-audit answers](../../../engine/reports/2026-12-14/rust-audit-answers.md), every row by the operator: SPEC-27, SPEC-28, SIM-29 and PRJ-19. Row 48 above names the work.

The analytics round's questions, rows 236 to 243, are answered in [round-7 answers](../../../engine/reports/2026-12-14/round-7-answers.md): the operator's Q243 (ANA-42: holding on keeps the stopped leg, read from the market), the rest from the records. Rows 46 and 47 above name the work.

Row 44's questions, rows 226 to 235, are answered in [row-44 answers](../../../engine/reports/2026-12-14/row-44-answers.md): the operator's Q228 (SIM-6 restated: a stock future held to expiry is a delivery too), the rest from the records and beonedge's running stacks. Row 45 above names the work.

Round 6's second questions, rows 215 to 225, are answered in [round-6 answers 2](../../../engine/reports/2026-12-14/round-6-answers-2.md): the operator's Q215 (ENG-13: the stock-option rows held out of the migration until the health gate passes), the rest from the records; Q216 restates SIM-6 and Q221 ANA-39's words. Row 44 above names the work.

Round 6's questions, rows 207 to 214, are answered in [round-6 answers](../../../engine/reports/2026-12-13/round-6-answers.md): the operator's Q207 (ANA-39 restated: attribution on seconds and minutes alike), Q210 (SIM-28: the replay follows a strategy on candles) and Q214 (SIM-20 stands), the rest from the records and beonedge's data; Q213 restates SIM-27. Rows 42 and 43 above name the work.

Round 5's questions, rows 175 to 206, are answered in [round-5 answers](../../../engine/reports/2026-12-13/round-5-answers.md): the operator's Q178 (ANA-41) and Q198 (UI-17: Both in run setup only), the rest from the records and beonedge's data; G13 restates SIM-27. Rows 38 to 41 above name the work.

Every question of round 3, rows 121 to 174 with Q-116 to Q-119 and Q-159, is answered in [answers](../../../engine/reports/2026-12-13/answers.md), with the rules it set: PRJ-17, PRJ-18, ENG-12 (replacing ENG-4), SID-5 to SID-7, BAR-8, SIM-25 to SIM-27, SPEC-26, UI-17 to UI-20, ANA-39, ANA-40, and REL-2 replaced. Build from it; rows 28 to 37 above name the work.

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

From your E9 report (each built as its meanwhile says; never decide one in code):

| Row | Question | Meanwhile |
| --- | --- | --- |
| Q308 | A candle day with no EQUITY record shows the stock's spot as null and is counted in `unread_days`: is that what a user should see? (your 3) | as built |
| Q309 | Candle-only index folders (NIFTY100 and the like) are left out of the underlyings: should they be listed? (your 4) | left out, each named by the scan |
| Q310 | "Market scan" on the home card and "Archive and scans" for the admin page: the right words? (your 5) | those words |
| Q311 | A chain file whose spot symbol names another stock: its own status, or `refused_candle_file` with the detail `not_a_tradingsymbol`? (your 6) | `refused_candle_file`, `not_a_tradingsymbol` |
| Q312 | RULES.md rule 12's "the security-id mapping": should it read "the instrument keys"? (your 16) | RULES.md unchanged |

Your other answers (7 to 15, 17) stand as the builder's choices, recorded in your report. **Q307** (Q184's key form, [the proposal](../../../market_data/reports/2026-12-15/q307-stock-option-keys.md)) was answered on 2026-12-15 as **SID-10**, under SID-9's explicit kind: `SOPT:NFO:M&M:<expiry>:<strike paise>:<CE|PE>`, a tradingsymbol verbatim. It is built in E9 T6c.

Q276 to Q306 were answered on 2026-12-15 ([row-49-50 answers](../../../engine/reports/2026-12-15/row-49-50-answers.md)); their work is row 51, built locally. Q249 to Q275 ([row-48 answers](../../../engine/reports/2026-12-15/row-48-answers.md)) were row 50's. A new question goes in your report; the local session gives it the next row, 316.

## Where things are

| | Read |
| --- | --- |
| every name and module | `docs/plans/next/architecture.md` |
| the API | `docs/plans/next/http-api.md` |
| the dashboard | `docs/plans/next/dashboard.md` |
| the simulator, fills, candle runs | `docs/engine/next/simulator.md` (§2's ohlc row and "An OHLC run") |
| the expression language | `docs/manual/expressions.md`, `docs/engine/next/strategy-spec.md` |
| candles and the FYERS files | `docs/market_data/next/candles-plan.md`, `docs/market_data/reference/fyers-historical-data.md` |
| instrument keys (E9, landed) | `docs/market_data/next/instrument-keys-plan.md`, [e9-keys](e9-keys/README.md); the retired ids in `docs/market_data/completed/security-id/security-id-plan.md` |
| the option simulator | `docs/completed/option-simulator/option-simulator.md` (built) |
| every decision, in full | `docs/records/decisions.json` (search the id) |

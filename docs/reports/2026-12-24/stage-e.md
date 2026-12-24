# Stage E, as it stands on 2026-12-24

**Written on Thursday 2026-12-24 on local `main` at `17ec721e`.** Each milestone was read from [the ledger](../../records/ledger.json), [the build log](../../records/buildlog.json), [the board](../../plans/next/board/README.md), the commits and the reports. No code changed for it.

## Where it stands

**Not closed, and no gate is claimed. The gate is the operator's.** Of stage E's 30 milestones, 23 have every task landed, and 215 of 227 tasks have landed. The seven others are listed under "What is still open". (Counted from the ledger: the 210 tasks it holds as landed at `17ec721e`, and five that landed since its last record or land with this report: E8 T3, E27 T23, E28 T11 and T11a, E29 T13.)

- **What the stage set out to do is built and measured:** every kind of run works on minute candles as it does per second, on the server's real data.
- **Claude's connection (E28) and the market data API over the candles (E29) are built and tried on the server.** Both are on the live stack since release 1.7.0, closed, and nobody is connected to either.
- **The full local CI is green** on all the code there is, at `ad8ce3c3`.
- **What is not finished:** the newest candles (E26) are still downloading, and the live parts need the operator.
- **The live stack is up to date.** It runs release 1.7.0 (`1940d8ed`) since 10:24 on 2026-12-24, after GitHub's CI passed whole on `e3b69229` (run 51507632765). It carries the fixes for overnight strategies (`b45a6b94`, `72b2e799`).
- **Six faults of the engine are known and not fixed,** because it is frozen. One of them can switch off an overnight strategy's overall stop ([the list](#what-the-stage-would-close-without)).

## What stage E was

It began on 2026-12-11 with C1's later tasks. The operator's asks and the reviews then widened it. In short:

| Part | Milestones |
| --- | --- |
| Runs on candles, and one strategy on both data types | E1, E2, E4, E17, E20, E23, E25 |
| The option simulator page and the charts | E3, E5, E10, E16, E19, E22 |
| Reviews of the analytics, the engine and today's runs | E6, E7, E8, E30 |
| Instruments by key | E9, E18 |
| Speed | E12, E13, E24, E27 |
| The candle files | E11, E14, E21, E26 |
| Other programs reading the data | E15, E28, E29 |

## The commits and the releases

| Commit | What it is |
| --- | --- |
| `1940d8ed` | Release 1.7.0, live since 10:24 on 2026-12-24. It changes only the version after `e3b69229`, on which GitHub's CI passed whole: run 51507632765, all nine jobs. |
| `17ec721e` | Local `main` when this was written, 66 commits ahead of GitHub then. |
| `ad8ce3c3` | The last code. The full local CI passed on it; the two commits after it change documents only. |
| `cf2bed88` | The version the run-kinds report ran on. |
| `9bcba8e2` | Release 1.6.0, live from 2026-12-23 to 2026-12-24. |
| `81821498` | The last code GitHub's CI passed whole before that: run 51356533759, all nine jobs. From 1.6.0's code it changes only three test files and the CI's own workflow. |
| `a91b2897` | The last commit pushed when this was written. Its CI run checked the scripts alone, since only records and documents had changed. |

| Release | Date | Milestones it first carried |
| --- | --- | --- |
| 0.2.0 | 2026-12-17 | E1 to E13, but for later tasks of E2, E4, E7 and E9, and E14's first task |
| 1.0.0, 1.0.1 | 2026-12-18 | E14's third task, E16, E17, E18's first task, E19 |
| 1.1.0 to 1.3.0 | 2026-12-18 | E20, E21, E22, E23 |
| 1.4.0, 1.4.1 | 2026-12-19 | E24 |
| 1.5.0 | 2026-12-21 | E25 |
| 1.6.0 | 2026-12-23 | E26's downloader, E27 |
| 1.7.0 | 2026-12-24 | E28 and E29, both closed until their Access applications exist, E30, E27's T23, the closes, and small fixes |

## The checks

**The full local CI passed on all of it, on 2026-12-24** (`tools/ci/local.sh`):

| Check | Run at | Result |
| --- | --- | --- |
| Rust | `ad8ce3c3` | 4,981 tests passed, 96.51% of lines covered |
| The journeys in a browser | `ad8ce3c3` | 228 of 228 passed |
| The three images | `ad8ce3c3` | built and started |
| The dashboard | `4f6f8d3e` | 3,148 tests passed |
| The Python worker and tools | `4f6f8d3e` | 1,711 tests passed |
| The release scripts | `4f6f8d3e` | passed |

- `4f6f8d3e` is `ad8ce3c3` with documents added, so all six rows read the same code.
- Everything on `main` after `ad8ce3c3` is documents, two paragraphs of the feed's manual among them.

**What went wrong while checking:** a script of the E29 check, run without a memory limit, used up the server's memory at 04:19 and 04:20. That stopped the test stack's app and worker, which were started again. The live stack did not restart.

**GitHub's CI has not seen this code.** It last passed the code whole at `81821498` (run 51356533759, all nine jobs). Between that commit and `ad8ce3c3`, 281 files under the code paths changed.

## Every milestone, against main

**E1, every run kind on candles: 18 of 18.** Sweeps, walk-forwards and hold-outs on candles; bars from 3 to 60 minutes built from the minutes; overnight and positional holds; a stock's cash, future and options; the hybrid run (`d176a137` to `13cab3dc`, close `6baa0320`). Evidence: the build log's E1, and one real run of each kind today: seven intraday runs and 153 sweep trials equal 1.6.0's, and 1,052 overnight cycles were checked ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md)).

**E2, one strategy on both data types, and the engine live: 14 of 15.** Lengths as durations (`24935a8d`), VWAP on candles with its gap to seconds measured ([e2-t11](../../engine/reports/2026-12-15/e2-t11-vwap-gap.md)), a candle minute that moves a book's legs together (`7303d668`), and the live deploy (`9bcba8e2`). Evidence: three strategies written once equal both their documents in all nine pairs of runs ([e2-t3-one-form](../../engine/reports/2026-12-23/e2-t3-one-form.md)). Open: T8, saving them on live.

**E3, the option simulator page: 12 of 12.** A day traded by hand: orders, payoff and Greeks, margin, alerts and the page (`aca88014` to `570bc26c`, close `38cab347`). Evidence: the build log's E3; [the manual](../../manual/simulator.md).

**E4, candle data on a par with seconds: 10 of 10.** VWAP and IV lines on a candle day, one choice of Seconds or Minutes, and the calendar that marks both (`be59a572` to `b3019b3b`, close `8b3795f0`). Evidence: the build log's E4, on the full local CI at `d167625a`.

**E5, the Fibonacci ladder on every price chart: 3 of 3** (`ddb38cf7`, `67c7cba8`, close `4257abf0`). Evidence: the build log's E5.

**E6, the analytics and CI review of 2026-12-11: 10 of 10.** Checks chosen by what changed, analyses that decide nothing dropped, Greek attribution in every run (`a862097c` to `801611fd`, close `448958df`). Evidence: [the review](../../engine/reports/2026-12-11/analytics-and-ci-review.md); the build log's E6.

**E7, the second analytics review: 7 of 7.** What is known only after the entry left the filters; each adjustment scored against holding on (`f841ad51` to `a5b63202`, close `10cf29d9`). Evidence: [the review](../../engine/reports/2026-12-14/analytics-review-2.md); the build log's E7.

**E8, the Rust audit of 2026-12-14: 17 of 17.** The audit's fixes and the answers to its questions: session days to expiry, crossings over gaps, freeze quantities and ticks from NSE's files, untraded contracts unknown everywhere (`7e3ad612` to `d45edd18`, documents `dabd2f67`). Evidence: the answers of [14](../../engine/reports/2026-12-14/rust-audit-answers.md) and [15 December](../../engine/reports/2026-12-15/row-49-50-answers.md). T3, the close, is this report and the run-kinds report (`13e9b745`).

**E9, instruments by key, the registry retired: 16 of 16.** A key is an instrument's identity everywhere, and scan records replace registration (`926ffb3f` to `60713d62`, close `a83f580d`). Evidence: the board's row 52 and the build log's E9: eight documents equal figure by figure, the first scan 21 min 52 s against over 2 hours, and the app's memory peak 544 MiB against 2,100.

**E10, the simulator fits the page: 5 of 5** (`0136779d` to `75c4b065`, close `7d7d34e3`). Evidence: its commits.

**E11, live futures carry no copied history: 3 of 3** (`55b845a4`, `fe23aebf`, close `3835258a`). Evidence: the build log's E11: every expired future identical after the rewrite, and none changed.

**E12, the home page reads each scan once: 1 of 1** (`44b4936f`), and **E13, answers leave compressed: 1 of 1** (`f6d83353`). Evidence: their commits, which give only the times before.

**E14, day bars built from the minutes: 4 of 4** (`1dafedbe`, `ef9dcad4`, close `8bbaebef`). Evidence: its commits: 472 impossible daily rows found and dropped, each named.

**E15, the market data inventory audited again: 0 of 1.** Held until the operator asks. E29's close would also close it.

**E16, the simulator's legs with stops, targets, trailing and re-entries: 5 of 5** (`06450f76` to `a116973c`, close `ec419b7b`). Evidence: its commits.

**E17, the candle chain's IV and Greeks: 3 of 3.** Asked from FYERS again, and computed from 2026-09-01 where it gives none (`81eca5ed`, `93111404`, `fb6a1bcb`). Evidence: its commits.

**E18, the answers to E9's questions: 1 of 2.** A stock's day without a cash candle says so (`46c9c0dd`). Open: T2, indices found only in the candle files, which waits for a builder feature (SRC-18).

**E19, the Legs tab scrolls and folds: 1 of 1** (`30a4d128`). Evidence: its commit.

**E20, delta strategies on candles: 13 of 13.** An option's delta on candles, a premium floor that waits, one position at a time, decisions on a strategy's own bars (`ece15741` to `5457d8d9`), and the delta-sell study (`0b6bfb41`). Evidence: its commits, and today's sweeps, which use these rules.

**E21, FYERS' 5-second candles: 2 of 2, built and then withdrawn** at the operator's word (`8bc6ee75`, `57a03886`). Nothing was downloaded.

**E22, expiry days marked in every day picker: 1 of 1** (`c4b386b5`), and **E23, straddle and IV candles on candle days: 2 of 2** (`4a69d9af`, `c75cf9b7`). Evidence: their commits.

**E24, a sweep's trials on the admin's thread counts: 8 of 8** (`9b96e06f` to `7009a8e3`). Evidence: the allocators compared (`93b4ff9a`), and the memory of 1 and 6 threads ([e27-only-if-measured](../../engine/reports/2026-12-24/e27-only-if-measured.md) §4).

**E25, earlier sessions' daily bars on candles: 1 of 1** (`8871e3ed`, SPEC-43). Evidence: the build log's E25: 61 trades over 824 days equal the run it replaced.

**E26, FYERS' candles after 2 December: 2 of 4.** The top-up command (`55cfaa27`) and MCX futures and options (`ce5edf28`). Open: T2 and T4, the downloads themselves. Today a stock had futures candles for 22 and 23 December and no cash candles yet.

**E27, read each file once: 24 of 24.** Files and work shared across a run, a sweep and a request (`27e03659` to `9c7adf43`, close `fc2e81dc`), then hybrid sweep trials that read each day together (T23, `0d7cffdd` to `f7cf85d1`). Evidence:
- **T1 to T21:** every result byte-identical to 1.5.0's over 416 trials, 541,180 trades and 1,081,572 fills, and a candle sweep of 216 trials in 10.6 minutes against 43.5 ([e27-read-once](../../engine/reports/2026-12-23/e27-read-once.md)).
- **T23:** 413 trials, 7,266 files, all byte-identical. A hybrid sweep of 8 trials on 6 threads peaks at 459 to 546 MiB, where it took 1.7 GiB. A sweep over the number of days in `spike()` got slower: 836 s against 604 on hybrid, though on more threads, and 15.6 s against 6.1 on a year of candles ([e27-t23-hybrid](../../engine/reports/2026-12-24/e27-t23-hybrid.md)).
- **T22 and T24 to T27 were removed,** each because the repeat it would save was measured and is small, or belongs to a job nobody runs yet ([e27-only-if-measured](../../engine/reports/2026-12-24/e27-only-if-measured.md)).

**E28, Claude reads StrategySpace: 13 of 16.** The endpoint, its sign-in, 33 tools that only read, the admin's page and the manual (`29fae2ce` to `ae6a53e6`, fixes to `a78ce70a`). Evidence: the trial on the test stack ([e28-mcp-test-stack](../../engine/reports/2026-12-24/e28-mcp-test-stack.md)). Every tool answers, those compared with their routes agree with them, and nothing can be changed through it.
- **The trial found** that three lists gave the oldest first and that five tools failed at their default page. Those and the rest of its list are fixed (`574a96a2` to `ad8ce3c3`). The fixed tools have not been asked again on the test stack.
- **No real Claude Code session has asked it a question yet.** The command-line program connected, but its own sign-in had expired. Eight other Claude sessions stood in for it.

Open: T12 the live part, T13 the close, and W1 to W4, tools that change something, which wait for the operator (PRJ-24).

**E29, the market data API serves the candles: 14 of 16.** Candles of 1 minute to 1 day from the files, the option chain at a minute, lists of what exists, and compressed answers (`c5e7c0d6` to `5173fe60`, the review's fixes `2857b053` to `654e508c`). Evidence: the check over the server's real files ([e29-feed](../../market_data/reports/2026-12-24/e29-feed.md)). 49,960,087 values of 4,473,808 candles equal the same files read by another decoder, and none differ. It held at most 86.7 MiB of its 256. Open: T14, live with its first application, and T15, the close.

**E30, what the closing runs found: 4 of 6.** Overnight strategies enter again after a missed entry (`b45a6b94`, ENG-16), read each day in its own form (`72b2e799`, ENG-17), and a settlement rate is no tie (`e3c104c8`, ENG-17), with five small app fixes (`08d30ff9` to `482d40d3`). All are built, none is live. Evidence: [e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §3 and §4. Open: T2, the stock option rows, entered on the test stack only, and T6, a long run's equity curve sent whole.

## What is still open

| Milestone | What | Waits for |
| --- | --- | --- |
| E2 T8 | the three strategies saved on live | the operator's account |
| E15 | the inventory audited again | the operator's ask, or E29's close |
| E18 T2 | indices with candles only | a builder feature |
| E26 T2, T4 | the candles from 3 December, and MCX since 2018 | the download, with a sign-in each day |
| E28 T12, T13 | live with the first real connection, then the close | the operator |
| E28 W1 to W4 | tools that change something | the operator's word |
| E29 T14, T15 | live with the first application, then the close | the operator's choice of who uses it (FEED-5) |
| E30 T2, T6 | the stock option rows on live; the equity curve | the operator's word |

## What the stage would close without

Each line is a limit known today, with where its detail is.

**Faults of the engine, not fixed**

The engine is frozen (ENG-14), so each waits for the operator's word. The files are under `crates/`. A and B were seen in today's runs, the rest in the code.

| | Fault | Where |
| --- | --- | --- |
| A | **One held option with no price at its exit spoils the rest of an overnight run.** Every later day's P&L is unknown and the overall stop stops working, with nothing said ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §5) | `ssp-core/src/sim/carry.rs:78` |
| B | **A stock's minutes-first hybrid run skips a day that has no cash candle,** even when the archive holds that day (the same, §5) | `ssp-core/src/backtest/candle.rs:253` |
| C | **The IV and Greeks the engine works out are always unknown for a stock's options.** It looks the name up among the indices only. So a stock option's attribution is unknown too (build log, E7) | `ssp-core/src/greeks.rs:134` |
| D | **An NSE future gets a lowest sale price on candles,** where SIM-27 gives futures none. It changes a fill only where the price would fall below one tick | `ssp-core/src/costs/ticks.rs:284` |
| E | **On candles, a stock strategy with no option leg does not enter at the moment its condition became true** (SIM-19). It enters at the next frame, if the condition still holds | `ssp-core/src/spec/crossed_entry.rs:24` |
| F | **A walk-forward on an index's 3- to 60-minute candles builds its windows from that timeframe's own folder alone.** The run itself also takes the days it builds from 1-minute candles (BAR-8) | `ssp-app/src/http/run_ohlc.rs:139` |

**Another fault, not fixed**
- **A spent hold-out can be locked again over the same dates** (the same report, §5).

**Faults of release 1.6.0, fixed in 1.7.0**
- **An overnight strategy stops entering** after its first missed entry (`b45a6b94`), and can crash on candles (`72b2e799`).
- **Once the stock option rows are entered, every stock future and stock option run is refused** (`e3c104c8`). Live has no such rows yet.
- **Rare: a sweep's trial could see extra earlier days** (`088e10d1`). It takes a candle sweep or walk-forward over `spike()`'s number of days or its series, whose first day is a special session that closes early, and an earlier day with a gap after that hour. A trial could then trade where its own run would not. No stored sweep on either stack is affected: neither has a session with hours of its own entered, and live had no sweeps.

**Not built**
- On candles: an index's future leg, a breakout over earlier days' range, `candles()` and `bars()` across days, and `GET /market/bars?source=candles` (build log, E1 and E4).

**Not measured or checked**
- The page times after E12 and E13: the commits give only those before.
- A run held across the change from candles to seconds, and every index but NIFTY in today's runs ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §6).
- Overnight sweeps and walk-forwards against the market data. They were compared between two engines only ([e27-t23-hybrid](../../engine/reports/2026-12-24/e27-t23-hybrid.md)).
- A real day's attribution residual (build log, E6).
- E28 through Claude Code itself, from outside, or on a server with live's 3 CPUs.
- E29 from outside.
- Why the first list of an index's market days after a restart takes up to 13 s ([e28-mcp-test-stack](../../engine/reports/2026-12-24/e28-mcp-test-stack.md) §10).

**What a result can and cannot say**
- Candle fills are approximate: a candle holds no bid or ask, and each run says so.
- Charges come from rows still marked unverified, and a stock's net P&L is unknown until its brokerage is entered.
- Before a split or bonus, a stock's cash candles are on another price scale than its futures and options: FYERS adjusts the cash candles alone. What a run on such a day does was not looked at ([e29-feed](../../market_data/reports/2026-12-24/e29-feed.md)).

## For the operator

1. **Whether to close the stage,** and on what: with the live parts of E28 and E29 and the downloads of E26 moved to a later stage, or after them.
2. **Which of the engine faults A to F to fix** ([the table](#what-the-stage-would-close-without)). Each changes what a run or a sweep gives, so the freeze (ENG-14) needs your word. A first: it can hold a position past its overall stop.
3. **When the fixes since 1.6.0 go live:** answered, they are live in 1.7.0. An overnight result made on live before it is not to be trusted: run it again.
4. **Whether a spent hold-out may be locked again over the same dates** (VAL-3 says once).
5. **A brokerage row for stocks, futures and stock options,** so their net P&L is known.
6. **The stock option rows on live** (E30 T2, ENG-13), only after the release that carries `e3c104c8`.
7. **How far to thin a long run's equity curve** (E30 T6).
8. **E28's live part, and whether Claude may ever start a run** (W1 to W4). Before it, sign in once to Claude Code's command-line program, so the trial's questions can be asked through it.
9. **Who uses the market data API** (E29, FEED-5), and what it should answer for a stock's strikes near the money before a split, where today it finds none.
10. **Questions 314 and 315:** whether a run should fill in the other source's days by default, and whether the server's hostname leaves the repository.
11. **Two leftovers on the server to remove:** the futures files from before E11's rewrite, and the unread `registry/` folder (build log, E11 and E9).

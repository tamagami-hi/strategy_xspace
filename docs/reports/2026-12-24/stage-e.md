# Stage E, as it stands on 2026-12-24

**Written on Thursday 2026-12-24 on local `main` at `17ec721e`, and brought up to date the same evening for E31, the operator's answers to it, whose code was then at `5a9d7f80`.** Each milestone was read from [the ledger](../../records/ledger.json), [the build log](../../records/buildlog.json), [the board](../../plans/next/board/README.md), the commits and the reports. No code changed for it.

## Where it stands

**Not closed, and no gate is claimed. The gate is the operator's.** Of stage E's 31 milestones, 25 have every task done, and 244 of 255 tasks are done. The six others are listed under "What is still open". (Counted from the ledger: the 215 tasks it held as landed before E31, 27 of E31's own, and E30's T2 and T6.)

- **What the stage set out to do is built and measured:** every kind of run works on minute candles as it does per second, on the server's real data.
- **Claude's connection (E28) and the market data API over the candles (E29) are built and tried on the server.** Both are on the live stack since release 1.7.0, closed, and nobody is connected to either.
- **The full local CI is green** on the code of release 1.7.0, at `ad8ce3c3`, and on E31's, at `24acea47` ([the checks](#the-checks)).
- **What is not finished:** the newest candles (E26) are still downloading, and the live parts need the operator.
- **The live stack is up to date.** It runs release 1.9.0 (`ec6e2ffc`) since 20:53 on 2026-12-24, after GitHub's CI passed whole on `8f96ff3f` (run 51607459225). Both of the evening's releases were tried on the test stack's real data first ([1.8.0](../../engine/reports/2026-12-24/e31-test-stack.md), [1.9.0](../../engine/reports/2026-12-24/e31-splits-test-stack.md)).
- **The six engine faults this report listed are fixed in release 1.8.0,** and so are eleven more found while they were being fixed ([the list](#the-engines-faults-fixed-in-release-180)).
- **A stock's run across a split or bonus could be wrong without saying so** ([the check](../../engine/reports/2026-12-24/stock-splits.md)). The table of splits that ends it (ENG-23) is in release 1.9.0. It counts once the admin has confirmed a row: TECHM and BOSCHLTD are proposed on live and wait for that.

## What stage E was

It began on 2026-12-11 with C1's later tasks. The operator's asks and the reviews then widened it. In short:

| Part | Milestones |
| --- | --- |
| Runs on candles, and one strategy on both data types | E1, E2, E4, E17, E20, E23, E25 |
| The option simulator page and the charts | E3, E5, E10, E16, E19, E22 |
| Reviews of the analytics, the engine and today's runs | E6, E7, E8, E30 |
| The operator's answers to this report | E31 |
| Instruments by key | E9, E18 |
| Speed | E12, E13, E24, E27 |
| The candle files | E11, E14, E21, E26 |
| Other programs reading the data | E15, E28, E29 |

## The commits and the releases

| Commit | What it is |
| --- | --- |
| `ec6e2ffc` | Release 1.9.0, live since 20:53 on 2026-12-24. It changes only the version after `8f96ff3f`, on which GitHub's CI passed whole: run 51607459225, all nine jobs. |
| `df56b2bc` | Release 1.8.0, live on 2026-12-24 from 19:43 to 20:53. It changes only records and the version after `e3856bdc`, on which GitHub's CI passed whole: run 51586740288, all nine jobs. |
| `1940d8ed` | Release 1.7.0, live on 2026-12-24 from 10:24 to 19:43. It changes only the version after `e3b69229`, on which GitHub's CI passed whole: run 51507632765, all nine jobs. |
| `17ec721e` | Local `main` when this was written, 66 commits ahead of GitHub then. |
| `24acea47` | E31's code as release 1.8.0 carries it: 46 commits after `cdc3b3cf`. The full local CI ran on it. |
| `5a9d7f80` | E31's code when this was brought up to date, one commit earlier. |
| `ad8ce3c3` | The last code of 1.7.0. The full local CI passed on it; the two commits after it change documents only. |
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
| 1.7.0 | 2026-12-24 | E28 and E29, both closed until their Access applications exist, E30 but for T2 and T6, E27's T23, the closes, and small fixes |
| 1.8.0 | 2026-12-24 | E31 but for T17, T27 and T28, and E30's T6 |
| 1.9.0 | 2026-12-24 | E31's T27 and T28 |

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
- Everything on `main` between `ad8ce3c3` and release 1.7.0 is documents and the version, two paragraphs of the feed's manual among them.

**E31's code, the code of release 1.8.0, had its own full run the same evening,** all of it at `24acea47`:

| Check | Result |
| --- | --- |
| Rust | 5,187 tests passed, 96.67% of lines covered |
| The Python worker and tools | 1,741 tests passed, 97.42% of lines covered |
| The dashboard | 3,216 tests passed |
| The release scripts | passed |
| The journeys in a browser | 229: 226 passed in the full run, and the three others, each stopped by a time limit on a busy laptop, when run alone |
| The three images | built and started |

**What went wrong while checking:** a script of the E29 check, run without a memory limit, used up the server's memory at 04:19 and 04:20. That stopped the test stack's app and worker, which were started again. The live stack did not restart.

**The code of release 1.9.0 had its own run,** on `f745629a` and `954a471c`: 5,233 Rust tests (96.71% of lines), 1,743 Python and 3,266 dashboard tests, the release scripts and 230 journeys passed, one of them, whose list of admin pages lacked the new one, after that was put right (`c106b3b9`).

**One of 1.8.0's three journeys run again measures speed,** the first chart of an analysis's page, with a limit of 200 ms. Run in turn eleven times on 1.8.0 and eleven on 1.7.0, it took 165 to 381 ms on the new pages and 158 to 492 ms on the old: the laptop's load, not the code.

**GitHub's CI passed the code of release 1.7.0 whole,** on `e3b69229` (run 51507632765, all nine jobs).

## Every milestone, against main

**E1, every run kind on candles: 18 of 18.** Sweeps, walk-forwards and hold-outs on candles; bars from 3 to 60 minutes built from the minutes; overnight and positional holds; a stock's cash, future and options; the hybrid run (`d176a137` to `13cab3dc`, close `6baa0320`). Evidence: the build log's E1, and one real run of each kind today: seven intraday runs and 153 sweep trials equal 1.6.0's, and 1,052 overnight cycles were checked ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md)).

**E2, one strategy on both data types, and the engine live: 14 of 14.** Lengths as durations (`24935a8d`), VWAP on candles with its gap to seconds measured ([e2-t11](../../engine/reports/2026-12-15/e2-t11-vwap-gap.md)), a candle minute that moves a book's legs together (`7303d668`), and the live deploy (`9bcba8e2`). Evidence: three strategies written once equal both their documents in all nine pairs of runs ([e2-t3-one-form](../../engine/reports/2026-12-23/e2-t3-one-form.md)). T8, saving them on live, was dropped by the operator (PRJ-27).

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

**E26, FYERS' candles after 2 December: 2 of 4.** The top-up command (`55cfaa27`) and MCX futures and options (`ce5edf28`). Open: T2 and T4, the downloads themselves. The stocks' minute files reach 23 December since the afternoon of 24 December. Their option chains of the 22nd and 23rd were still missing at 16:47 ([the day files](../../engine/reports/2026-12-24/e31-day-files-and-rows.md)).

**E27, read each file once: 24 of 24.** Files and work shared across a run, a sweep and a request (`27e03659` to `9c7adf43`, close `fc2e81dc`), then hybrid sweep trials that read each day together (T23, `0d7cffdd` to `f7cf85d1`). Evidence:
- **T1 to T21:** every result byte-identical to 1.5.0's over 416 trials, 541,180 trades and 1,081,572 fills, and a candle sweep of 216 trials in 10.6 minutes against 43.5 ([e27-read-once](../../engine/reports/2026-12-23/e27-read-once.md)).
- **T23:** 413 trials, 7,266 files, all byte-identical. A hybrid sweep of 8 trials on 6 threads peaks at 459 to 546 MiB, where it took 1.7 GiB. A sweep over the number of days in `spike()` got slower: 836 s against 604 on hybrid, though on more threads, and 15.6 s against 6.1 on a year of candles ([e27-t23-hybrid](../../engine/reports/2026-12-24/e27-t23-hybrid.md)).
- **T22 and T24 to T27 were removed,** each because the repeat it would save was measured and is small, or belongs to a job nobody runs yet ([e27-only-if-measured](../../engine/reports/2026-12-24/e27-only-if-measured.md)).

**E28, Claude reads StrategySpace: 13 of 16.** The endpoint, its sign-in, 33 tools that only read, the admin's page and the manual (`29fae2ce` to `ae6a53e6`, fixes to `a78ce70a`). Evidence: the trial on the test stack ([e28-mcp-test-stack](../../engine/reports/2026-12-24/e28-mcp-test-stack.md)). Every tool answers, those compared with their routes agree with them, and nothing can be changed through it.
- **The trial found** that three lists gave the oldest first and that five tools failed at their default page. Those and the rest of its list are fixed (`574a96a2` to `ad8ce3c3`). The fixed tools have not been asked again on the test stack.
- **No real Claude Code session has asked it a question yet.** The command-line program connected, but its own sign-in had expired. Eight other Claude sessions stood in for it.

Open: T12 the live part, T13 the close, and W1 to W4, tools that change something, which wait for the operator (PRJ-24).

**E29, the market data API serves the candles: 14 of 16.** Candles of 1 minute to 1 day from the files, the option chain at a minute, lists of what exists, and compressed answers (`c5e7c0d6` to `5173fe60`, the review's fixes `2857b053` to `654e508c`). Evidence: the check over the server's real files ([e29-feed](../../market_data/reports/2026-12-24/e29-feed.md)). 49,960,087 values of 4,473,808 candles equal the same files read by another decoder, and none differ. It held at most 86.7 MiB of its 256. Open: T14, live with its first application, and T15, the close.

**E30, what the closing runs found: 6 of 6.** Overnight strategies enter again after a missed entry (`b45a6b94`, ENG-16), read each day in its own form (`72b2e799`, ENG-17), and a settlement rate is no tie (`e3c104c8`, ENG-17), with five small app fixes (`08d30ff9` to `482d40d3`). All those are live in 1.7.0. T2, the stock option rows, are on live since 16:08, equal to the test stack's ([the rows](../../engine/reports/2026-12-24/e31-day-files-and-rows.md#3-the-stock-option-rows-on-live-e30-t2-eng-13)). T6, a long run's equity curve sent at the size its chart shows (`ea3fffdc`, ANA-44), is in 1.8.0. Evidence: [e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §3 and §4, and the commits.

**E31, the operator's answers of 2026-12-24, built: 27 of 29.** The engine's faults ([below](#the-engines-faults-fixed-in-release-180)), and:
- **A hold-out's dates are spent for good** (`5a7989bf`, VAL-11): a new hold-out that shares a day with a spent one is refused, naming it.
- **A run reads only the data its settings name, and names the days it left out for that** (`cc2b41b1`, PRJ-25). One place broke the rule: the box ticked under Seconds stayed ticked after Minutes was chosen. The setups now count the candle days a run would walk (`9a1d0bdc`, ENG-19).
- **Claude's server and the market days** (PRJ-26): an index's first list of days after a restart opens no unchanged file (`22bda232`), a call refused as busy is not logged and a refused connection is, at most once an hour for each reason (`86666d1a`), and past days' bars are read from the candle files (`0d27520d`). The review's fixes are `07b10cf8`. What a run left out is given to Claude five at a time, so it no longer fills an answer (`1083757f`).
- **The candle files:** an impossible daily bar is left out and named (`10cf6737`, SRC-23), a FYERS process holds 106 to 294 MB where it held 3.1 to 3.8 GB on a made-up log of 687 MB (`b9e76588`), and the market data API says why a stock has no strike near the money before a split (`4aca4cba`, FEED-6).
- **The replay's MTM chart** fills its profit and loss as they move, and reads its change in rupees (`edc8fb48` to `8b0df87e`).
- **The setting `SSP_MAX_EVENTS_PER_RUN`,** which nothing read, is gone (`e68af2ff`, PRJ-27).
- **On real data** (T16 with it): [what the test stack showed](../../engine/reports/2026-12-24/e31-test-stack.md). The five overnight runs of 2024 leave 2 or 3 days unknown where they left 109 to 145, and Claude's server answered ten questions of ten.
- **In release 1.9.0:** test dates chosen by year, from the weekly expiries by default (`ae72ecf3`, `aa21a976`, UI-25), and a table of splits and bonuses, proposed from NSE's lot files and confirmed by the admin (`02af1c34` to `db6a2a6a`, ENG-23).
- **A stock's run across a split,** checked and not fixed ([the check](../../engine/reports/2026-12-24/stock-splits.md)).

Evidence: each commit's tests, seen failing before its fix or proven once by breaking the code. The two changes to the FYERS downloader have run on the server ([the day files](../../engine/reports/2026-12-24/e31-day-files-and-rows.md)); the engine's changes ran on the test stack's real data; T28 did so before release 1.9.0. Open: T15, the last leftovers, and T17, the close.

## What is still open

| Milestone | What | Waits for |
| --- | --- | --- |
| E15 | the inventory audited again | the operator's ask, or E29's close |
| E18 T2 | indices with candles only | a builder feature |
| E26 T2, T4 | the candles from 3 December, and MCX since 2018 | the download, with a sign-in each day |
| E28 T12, T13 | live with the first real connection, then the close | Cloudflare, set up with the operator (PRJ-26) |
| E28 W1 to W4 | tools that change something | the operator's word |
| E29 T14, T15 | live with the first application, the operator's own research scripts (FEED-6), then the close | Cloudflare, set up with the operator |
| E31 T15 | two folders on the server that nothing reads, and the local branch `archive/d75-capacity` | the operator sees the folders' exact files first (PRJ-27) |

## What the stage would close without

Each line is a limit known today, with where its detail is.

### The engine's faults, fixed in release 1.8.0

The engine is frozen (ENG-14), so each was fixed on the operator's word. The first six are the ones this report listed (ENG-18). A and B were seen in this day's runs, the rest in the code.

| | Fault | What 1.8.0 does | Commits |
| --- | --- | --- | --- |
| A | One held option with no price at its exit spoiled the rest of an overnight run: every later day's P&L was unknown, and the overall stop stopped working | that position is left out of every figure, whole, and named; the next one starts from a known profit and loss, and its overall stop works | `b4431f21`, `7a171808`, `955b90e3` |
| B | A stock's minutes-first hybrid run skipped a day with no cash candle, even when the archive held it | the day runs on the archive's seconds | `15a32b81` |
| C | The IV and Greeks the engine works out were always unknown for a stock's options, and so was their attribution | they are worked out as an index option's are | `37e4da81` |
| D | An NSE future got a lowest sale price on candles, where SIM-27 gives futures none | none, in a run, a view and the worker's cost table | `8c110cf8`, `044e1ef1` |
| E | On candles, a stock strategy with no option leg did not enter at the moment its condition became true (SIM-19) | it does | `523b5040`, `044e1ef1` |
| F | A walk-forward on an index's 3- to 60-minute candles built its windows from that timeframe's own folder alone | from the days its runs walk, those built from 1-minute candles included | `08e41992` |

Eleven more were found while those were fixed, by a check of every rule that reads the underlying's price ([its table](../../engine/next/strategy-spec.md#5a-every-rule-that-reads-the-underlyings-price-and-where-it-works)) and by the reviews:

| Fault | What 1.8.0 does | Commits |
| --- | --- | --- |
| A stop, target or trail on the underlying never fired on a stock's shares or futures, and nothing said so | it fires, on the stock's own cash price (ENG-19) | `a81de9e5`, `72453edb` |
| On candles, a condition on `spot` never held in a stock strategy of futures alone | it does (ENG-19) | `9debc524` |
| Seconds first, a stock's day whose archive file is refused was left out though the candles held it | it runs on candles (ENG-19) | `0d876112`, `72453edb`, `60360217` |
| Per second, a stop, target or trail on the underlying never fired in an index strategy of futures alone | it fires, on the index's own spot (ENG-20) | `31880c35` |
| On candles, a stock option strategy that enters on a breakout of the stock's price never entered | it does (ENG-20) | `d17c3aa9` |
| An index option filled in its day's last step and held overnight never had its stop on the underlying judged | it is judged from the next session on (ENG-21) | `1c6569dd` |
| A stock future on candles, held to its expiry, had an unknown result | it settles at the stock's own closing price, where its cash candles hold the day (ENG-21) | `fcd54c67` |
| Two kinds of stock strategy ran and never traded, saying nothing: one with no option leg that reads an option's price, and one per second with a regime filter | each is refused before it runs, with the reason (ENG-21) | `3697da50`, `768bb157` |
| `pcr()` and `iv_rank()` were never known in an index strategy of futures alone, and a day whose option chain could not be read said nothing | both work per second (ENG-22), and such a day says why (ENG-21) | `594ccd06`, `3e32d5d3` |

**Who is affected:** overnight and positional strategies that met A, stock strategies, index strategies of futures alone, and walk-forwards on 3- to 60-minute candles. An intraday run of an index's options gives what it gave before: every stored reference result passes unmodified but one, a hybrid overnight run, changed because it asserted the unknown total of an expiry with no settlement (`7a171808`).

**Another fault, fixed in release 1.8.0**
- **A spent hold-out could be locked again over the same dates** ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §5). Now it is refused (`5a7989bf`).

**Faults of release 1.6.0, fixed in 1.7.0**
- **An overnight strategy stops entering** after its first missed entry (`b45a6b94`), and can crash on candles (`72b2e799`).
- **Once the stock option rows are entered, every stock future and stock option run is refused** (`e3c104c8`). Live got its rows on 1.7.0, which has the fix.
- **Rare: a sweep's trial could see extra earlier days** (`088e10d1`). It takes a candle sweep or walk-forward over `spike()`'s number of days or its series, whose first day is a special session that closes early, and an earlier day with a gap after that hour. A trial could then trade where its own run would not. No stored sweep on either stack is affected: neither has a session with hours of its own entered, and live had no sweeps.

**Not built**
- On candles: an index's future leg, a breakout over earlier days' range, and `candles()` and `bars()` across days (build log, E1 and E4). `GET /market/bars?source=candles`, which stood here, is built (`0d27520d`).
- The table of splits (ENG-23) and the dates chosen by year (UI-25).

**Not measured or checked**
- The page times after E12 and E13: the commits give only those before.
- A run held across the change from candles to seconds, and every index but NIFTY in today's runs ([e8-run-kinds](../../engine/reports/2026-12-24/e8-run-kinds.md) §6).
- Overnight sweeps and walk-forwards against the market data. They were compared between two engines only ([e27-t23-hybrid](../../engine/reports/2026-12-24/e27-t23-hybrid.md)).
- A real day's attribution residual (build log, E6).
- **E31's fixes on the server's real data.** The overnight runs of 2024 that met fault A have not been run again on the new code.
- E28 through Claude Code itself, from outside, or on a server with live's 3 CPUs.
- E29 from outside.
- The first list of an index's market days after a restart, on the server. It took up to 13 s ([e28-mcp-test-stack](../../engine/reports/2026-12-24/e28-mcp-test-stack.md) §10), because every candle chain file was opened again. The fix was measured on another computer alone: 1,352 ms before and 32 ms after, over 2,009 made-up files (`22bda232`).

**What a result can and cannot say**
- Candle fills are approximate: a candle holds no bid or ask, and each run says so.
- Charges come from rows still marked unverified, and a stock's net P&L is unknown until its brokerage is entered.
- **A stock's run across a split or bonus can be wrong without saying so.** FYERS adjusts a stock's cash candles, and a contract that was alive at the split only in part. Since the lot table begins this concerns two stocks: leave out TECHM before 30 November and BOSCHLTD before 23 December 2026, for futures and options, and hold no position across those days ([stock-splits](../../engine/reports/2026-12-24/stock-splits.md)).
- A held day on which a contract has no price at the close is still unknown, and so is the run's total, even when its exit was priced later ([the simulator](../../engine/next/simulator.md), "A position held overnight").
- A copy of a strategy may lock dates the original has spent, since a copy is a strategy of its own ([sweeps](../../manual/sweeps.md#the-hold-out)).

## For the operator: what was asked, and the answers of 2026-12-24

1. **Whether to close the stage, and on what:** it closes after Claude's server and the market data API are connected (PRJ-27).
2. **Which engine faults to fix:** all six (ENG-18), then those found on the way (ENG-19 to ENG-22). In release 1.8.0.
3. **When the fixes since 1.6.0 go live:** they are live in 1.7.0. An overnight result made on live before it is not to be trusted: run it again.
4. **Whether a spent hold-out may be locked again:** no (VAL-11). In release 1.8.0.
5. **A brokerage row for stocks, futures and stock options:** still open. The live plans hold rows for index options alone, so a stock's net P&L stays unknown.
6. **The stock option rows on live:** entered at 16:08 ([the rows](../../engine/reports/2026-12-24/e31-day-files-and-rows.md#3-the-stock-option-rows-on-live-e30-t2-eng-13)).
7. **How far to thin a long equity curve:** to what its chart can show, keeping every high and low, with the stored files whole (ANA-44). In release 1.8.0.
8. **Claude's server:** Cloudflare is set up later, with the operator, and until then a stand-in asks its questions (PRJ-26). Whether Claude may ever start a run (W1 to W4) stays open.
9. **Who uses the market data API:** the operator's own research scripts first, and only programs the operator alone uses (FEED-6). A stock's strikes near the money before a split stay refused, and the answer now says why.
10. **Questions 314 and 315:** a run uses only the data its settings name (PRJ-25). The hostname stays in the repository (REL-7).
11. **The leftovers on the server:** they go, once the operator has seen their exact files (PRJ-27). Not removed yet.

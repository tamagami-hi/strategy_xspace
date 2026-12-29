# E34: what-if, the market simulated from any minute of a past day

**Status:** written 2026-12-26 by the local session for the cloud agent, against the code at release 1.10.0 and `main` `d78f0cd8`. **Approved by the operator on 2026-12-26** ("Approve the plan"), with every number marked **[p]**, which the plan proposed (ENG-30, ENG-31, UI-30). Kept in line with what was decided since. **Where it stands on 27 December 2026:** stage 1 is built (T3 to T11, and T40, T44, T47, T48, T50 to T52, T54, T56, T59, T60) and has read NIFTY's free days, on which the rule passes its marks; T14 and T15 are built; no lock has been opened for a question. It follows [the research in one document](../../../../engine/reference/what-if-paths.md) and its two full reports, [the models](../../../../engine/reports/2026-12-25/what-if-models.md) and [how firms do it](../../../../engine/reports/2026-12-25/what-if-in-production.md).

| File | Holds |
| --- | --- |
| [measure.md](measure.md) | stage 1, T3 to T13: how option volatility answers the index, measured on our own days, with the pass marks fixed before; T40, what time alone takes from a premium, and T48, the same on BANKNIFTY; T44, the premium after a fast move; T47, the clock that learns |
| [market.md](market.md) | stage 2, T14 to T25: the 2,000 paths, the option prices along them, the redrawing at every minute, the routes; T34, the nights; T41, the Greeks by a real step; T43 and T45, the peak of a fast move; T57, days that turn; T64, the paths ranked by how close the market runs to them; [what the research adds](market.md#what-the-research-adds) to the paths, with its own tests; T49, the last half hour of a monthly expiry day |
| [page.md](page.md) | stage 3, T26 to T32, T42, T46, T55, T58 and T65: the What if page |
| [answers.md](answers.md) | what the engine answers to the page, one invented answer for each route of T24 |

T1 (the research) is done; T2 is this plan. Paths without a crate are under `crates/ssp-core/src/`; `ssp-app/src/` is under `crates/`; test paths start at `tests/`.

## The goal, in the operator's words

- **2026-12-25** (ENG-27): "first I want the market scenarios to be as much exact as possible. Like the what if scenarios of extreme market movements, and as well as any other market movements which we can simulate." Strategies on the same scenarios come afterwards, when the operator is satisfied with the market part.
- **2026-12-26, the page:** charts first, the spot on top, below it as many as wanted on one long page: "it should not be capped". **Decided anew the next day** (UI-34): big charts that stay on the left, 70 of 100, and a column that scrolls on the right, still with as many charts as wanted ([page.md](page.md#the-frame-and-what-stands-where)).
- **2026-12-26, the picture:** "all highly probabilistic scenarios in the chart, with the most extreme, the normal, and with the both extremes, the normal one as highlighted separately, and as well as the actual data that comes along from the saved files"; the engine is "not going to be able to see" what the market did afterwards; "at every next minute data in the simulation what if should be redrawn, I mean remade for those 2000 variations", and each time it points out "the new both extremes and the normals".

**In plain words:** stop a past day at any minute. The tool draws 2,000 ways the rest of the day could go, shows the two edges and the normal one, and prices the options along them as the real market would. Then the day plays, and at each new minute the picture is made again from what is known by then.

## What is decided

Lines 1 to 13 are ENG-30, lines 14 and 15 UI-30 and UI-29, the page's frame UI-34; that the measured numbers stay off the repository is ENG-31.

1. **The market first, strategies later** (ENG-27). Nothing here runs a strategy.
2. **NIFTY first, SENSEX second.** The rule is made on NIFTY alone; SENSEX is offered only if the same rule passes there. The other indices come later.
3. **To the day's close first,** and only over the time that is left: from 15:00 the paths cover the 30 minutes to 15:30, made of the same half hour of past days. Then over nights to the expiry, as a step of its own (T34).
4. **The nearest expiry only.** 0 and 1 trading day left carry the marks. The monthly expiry comes in a second version.
5. **Measured before released.** Nothing that draws a path or shows a price is released unless the volatility rule passes its marks ([measure.md](measure.md#the-pass-marks)). Its code may be built before (line 24).
6. **2024 is locked, and everything from 1 September 2026.** They are opened once, at the end, and what they say stands.
7. **The price of an option** is Black's formula on the forward the chain itself implies. The smile answers a move by one dial, set apart for falls and rises and by time left, not held between the two simple rules, and the passing of time by a second one and a drift of its own.
8. **The paths** are past surprises scaled to the size expected now (India VIX, today so far, the last days), big jumps too. Each follows the index of one past day from its minute to the close (ENG-55; until 29 December 2026 it took runs of one to two hours from several days), and days that began with a similar India VIX are taken more often. 2,000 at once.
9. **The engine never sees the rest of the day.** It is given the data up to the minute and nothing else, and a test proves it.
10. **Everything is made again at every minute,** the 2,000 paths, the edges and the three highlighted lines, **with the same dice,** so the picture moves because the market moved.
11. **The edges** are, at every minute, the 20th lowest and the 20th highest of the 2,000 levels. **The three lines** are real paths: the one that stays nearest the lower edge all the way, the one nearest the middle, the one nearest the upper edge.
12. **A cloud is judged by the edges drawn earlier,** never by how good it looks when redrawn: 15 minutes later, 60 minutes later and at the close. The lower and the upper edge are judged each by itself, and calm, middle and nervous starts each by themselves. The test is made from every half hour after the open, 09:45 to 15:15, each start with its own table ([market.md](market.md#the-marks-for-paths-and-prices)). **A group that has not passed is not shown as trusted.**
13. **No percentages, and no chance beside a path,** until marks B and C pass ([market.md](market.md#the-marks-for-paths-and-prices)). **Extreme days carry no chance, ever.** They are named cases.
14. **Everyone who can sign in to StrategySpace may use it.** It has no lock of its own.
15. **A page of its own, named "What if"** (UI-32), in the menu group with Replay and Simulator (UI-29), at `/what-if`.
16. **Both kinds of our data** (the operator, 2026-12-26, on a call): a what-if plays on a day of FYERS' one-minute candles and on a day of our own per-second data, held since 1 September 2026, some 80 days. In both cases the 2,000 paths are drawn from the years of minute data and tested on the per-second days: 79 days are held, 35 of them with 0 or 1 day left, and one dial alone rests on 140. They are drawn again once a minute; on a per-second day the seconds in between follow the price among the paths. How: [market.md](market.md#the-two-kinds-of-data).
17. **How much of a premium time alone will take until the expiry, and the option's Greeks** (ENG-32, the operator, 2026-12-26): "i would also like to add a feature to the engine what if engine that is to add the premium value that theta decay will eat until the time of expiry". What it is and how it is proven: [measure.md](measure.md#what-time-alone-takes). It rests on the clock, not on the volatility rule, so its proof waits for no gate and opens no locked day.
18. **Whether the premium at the peak of a fast move can be reached again** (ENG-33, the operator, 2026-12-26): "during that extreme move's peak point, can those prices be reached again even after when the market cools down? Because theta decay will be in place for the premiums. ... for the buy side it's, I think, actually hard". Added with four choices, before any real price was looked at for it: the peak is the highest price since the fast move began; reached again is the price at the end of a minute at or above it; the prices after a fast move are tested 30 and 60 minutes after the furthest point, within 7.5% for near options and 10% for far ones, falls and rises each by itself; how often the peak comes back is shown only after a test of its own. [The check](measure.md#after-a-fast-move), [the engine](market.md#t43-the-peak-and-what-it-takes-now), [the page](page.md#the-right-column).
19. **What the research of 26 December adds** (ENG-36, the operator, 2026-12-26, "Yes, build it", to one page of it). Six things, in this order, each kept only if it passes a test written down before it is built:
    1. the forces in rupees: what the index, time, volatility, the smile and the futures gap have added to a premium or taken from it so far, adding up to the price ([market.md](market.md#the-forces-in-rupees), T19 and the page);
    2. a clock that learns how days have changed ([measure.md](measure.md#the-memory-of-the-clock), T47);
    3. volatility that cools after a fast move, built only if T44 asks for it. T44 has passed on both sides, so it is not built;
    4. a path that remembers its last hour, falls apart from rises ([market.md](market.md#a-path-that-remembers), T17);
    5. the forward's gap, the tilt and the bend of the smile carried along a path, fading back ([market.md](market.md#small-moves-that-fade), T17);
    6. the last half hour of a monthly expiry day by its own size ([market.md](market.md#t49-the-last-half-hour-of-a-monthly-expiry-day), T49).

    **2024 stays shut longer than planned:** the clock, the memory of the dials (T50) and the cooling belong to the rule, and 2024 can judge the rule only once, so it is opened when all three are settled. **The order is loosened, no mark is:** T44's program, T14 and T15 hang on no number of the rule and are built once the free days have passed (T12), before 2024 is opened; what else may be built early stands in line 24. If 2024 fails, that code lies unused. All of What if goes to live as one release, 2.0.0, with the nights if they pass (REL-8).
20. **The rule's dials may give old years less weight** (ENG-37, the operator, 2026-12-26, "Yes, allow it"), chosen as the clock's memory is, and measured beside the dials that count every day alike; which of the two stands is decided by a rule written down before the run ([measure.md](measure.md#the-definitions), T50). **Failed on the free days:** the dials that count every day alike stay.
21. **Volatility weighs more the further out an option lies** (ENG-38, the operator, 2026-12-26): "You should include volatility as well in mix where going to further options the weight of volatility increases and near option works with the clock and as well as a less weighted volatility." One number says how fast the smile bends as the time left runs out. The form is written down before a price is read for it, tried on made-up markets first, and dropped by a rule that is fixed beforehand ([measure.md](measure.md#the-bend-grows-as-the-time-left-runs-out), T52). It belongs to the rule, so it is settled before 2024 is opened. Whether the premiums agree, NIFTY's own say (ENG-42, the operator, 2026-12-26: "Yes, let prices decide."): how the usual smile grows is made from the smiles' shapes alone, and the real premiums judge it by a rule fixed beforehand. By day the average decides, and single predictions may not get worse (ENG-43, the operator, 2026-12-26: "ok then average decides it then.") ([measure.md](measure.md#real-premiums-decide), T56). **Passed by day on NIFTY's free days,** which can stop it and not prove it. So BANKNIFTY and FINNIFTY test it before 2024 is opened (ENG-47, T61); the night is settled with the nights (T34).
22. **Days that turn** (ENG-44, the operator, 2026-12-26): "Prepare What if for two-phase days like 22 December: a hard fall (or rise) and a full turn back, with volatility cooling faster than the rule." Two marks more for the paths, fixed before any day was counted ("Yes, use them."): turns come as often as on real days, and volatility cools after them as widely; the page shows how many paths turn and what a put and a call are worth on them. Which path comes, nobody can say ([market.md](market.md#days-that-turn), T57, T58).
23. **Three of the rule's numbers that follow the days** (the operator, 2026-12-26: "actively look for number that can be helpful and then optimize"): the drift and the answers to a fall and to a rise, learnt from the days before alone, were tried beside the rule, by a rule fixed beforehand ([measure.md](measure.md#the-numbers-that-follow-the-days), T59). **Failed on the free days:** left out, and not tried again on them.
24. **What may be built before the gates** (ENG-46, the operator, 2026-12-26). The code of the paths, their prices and the drawing of one day (T16 to T20) before gate A. The page and its routes (T23, T24, T26 to T31 and what belongs to them) before gates B and C, **on a branch and on the test stack only,** to be looked at: every picture says that the paths are not tested yet, and nothing of it is released before both gates are passed. No gate and no test falls away. **A trial on a running day,** Monday 28 December 2026, belongs to it: a command away from live, for looking alone, which says the same ([measure.md](measure.md#the-days-and-their-locks) names what it may read).
25. **What if one share, or the banks, move** by so much in the next hour (ENG-39, the operator, 2026-12-26): asked for the five heaviest shares and for the banks as one. It answers an if and foretells nothing, the 2,000 paths stay made from the index alone, and it opens nothing of 2024 ([market.md](market.md#t53-what-if-one-share-or-the-banks-move), T53).
26. **The day's pivot levels as marks and no force** (UI-33, the operator, 2026-12-26), each with how many of the 2,000 paths reach it ([page.md](page.md#t55-the-pivot-levels-as-marks), T55).
27. **The drawn paths ranked by how close the market runs to them** (UI-35, the operator, 2026-12-27, "Yes, like this"): one picture is kept, and at every minute since then its 2,000 paths are held against what the index did. The ten closest are shown with a score from 1 to 100 and a colour of their own; the upper extreme is green, the lower one red, the normal line white (dark on the light theme), and the market stands in neutral candles. The score is a fit so far and no percentage, and there is none in the first 15 minutes. **The page says "closest so far", and never likely before a test on past days has passed,** whose marks are fixed before a real day is read. Built before 2024 is opened (the engine and the test T64, [market.md](market.md); [the page](page.md#t65-the-ten-closest-paths-on-the-page-the-market-as-candles) T65).

## The order of work, and its gates

**cloud** builds; **local** needs the market data, the server or tally. One commit a task.

| # | Task | Part | Who | Needs first |
| --- | --- | --- | --- | --- |
| T3 | The days, their locks, and the record of an opening | [measure](measure.md) | cloud | the approval |
| T4 | The clock that counts how much the market moves | [measure](measure.md) | cloud | T3 |
| T5 | One minute's forward and smile, from what traded | [measure](measure.md) | cloud | T4 |
| T6 | The two simple rules, the dial, and the settlement average | [measure](measure.md) | cloud | T5 |
| T7 | The errors in rupees, and the making of a rule year by year | [measure](measure.md) | cloud | T6 |
| T8 | Marks A, worked out by code | [measure](measure.md) | cloud | T7 |
| T9 | `ssp-app check whatif measure`, proven on a made-up market | [measure](measure.md) | cloud | T8 |
| T10 | Volatility's own part, and the nights | [measure](measure.md) | cloud | T7 |
| T11 | Spreads, and the exam against bid and ask | [measure](measure.md) | cloud | T7 |
| T12 | Run on the free days, choose the rule, the report | [measure](measure.md) | **local** | T9 to T11 |
| T13 | The locked days opened: **gate A** | [measure](measure.md) | **local** | T12, T47, T50, T52, T54, T56, T59, T61, T64, T65, and T44 read on the free days |
| T14 | The table of past minutes, kept up to date | [market](market.md) | cloud | T12 passed |
| T15 | What is known at a minute: the guard | [market](market.md) | cloud | T12 passed |
| T16 | The draws: the same dice from one minute to the next | [market](market.md) | cloud | T14, T15 (before gate A: ENG-46) |
| T17 | The 2,000 paths, index and volatility together | [market](market.md) | cloud | T16 |
| T18 | The cloud, the edges, the lines and their table | [market](market.md) | cloud | T17 |
| T19 | Prices along the paths, the settlement, halts, spreads | [market](market.md) | cloud | T17 |
| T20 | `ssp-app check whatif paths`: marks B and C, and the redraw's time | [market](market.md) | cloud | T18, T19 |
| T21 | Run on the free days, then on 2024: **gate B** | [market](market.md) | **local** | T20 |
| T22 | The redraw timed on the server: **gate C** | [market](market.md) | **local** | T20 |
| T23 | The what-if inside the replay session | [market](market.md) | cloud | T20 (on a branch before gates B and C: ENG-46) |
| T24 | The routes | [market](market.md) | cloud | T23 |
| T25 | Checked against each new day by itself | [market](market.md) | cloud | T20 |
| T26 to T31 | The page | [page](page.md) | cloud | T24 |
| T32 | The manual, the documents, the journeys | [page](page.md) | cloud | T31 |
| T33 | The full local CI, the test stack, the operator's look | below | **local** | T32 |
| T34 | Over the nights to the expiry, by the same marks | [market](market.md#t34-over-the-nights) | cloud, then local | T33 |
| T35 | Live | below | **local**, on the operator's word | gates A, B and C; T33, T34 and every other task before it (REL-8) |
| T36 | The close | below | **local** | T35 |
| T40 | What time alone takes, and its proof | [measure](measure.md) | cloud; the run is **local** | T7 |
| T41 | The Greeks by a real step, and the move that makes good what time takes | [market](market.md) | cloud | T19 |
| T42 | Both beside the contract, on the page | [page](page.md) | cloud | T28, T30, T41 |
| T43 | The peak of a fast move, and what it takes now | [market](market.md) | cloud | T19, T41 |
| T44 | After a fast move, the premium against the rule | [measure](measure.md) | cloud; the run is **local**, before gate A | T47; the run T12 |
| T45 | How often the peak comes back, and its check | [market](market.md) | cloud; the run is **local** | gate B, T43 |
| T46 | The peak beside the contract, on the page | [page](page.md) | cloud | T42, T43, T44 passed |
| T47 | The clock that learns | [measure](measure.md) | cloud; the runs are **local** | T4 |
| T48 | What time alone takes, proven on BANKNIFTY | [measure](measure.md) | cloud; the run is **local** | T40, T47 |
| T49 | The last half hour of a monthly expiry day by its own size | [market](market.md) | cloud | T17 |
| T50 | The rule's dials choose their memory | [measure](measure.md) | cloud; the run is **local** | T7, T47 |
| T52 | Volatility weighs more the further out an option lies | [measure](measure.md#the-bend-grows-as-the-time-left-runs-out) | cloud; the runs are **local** | T47, T50 |
| T53 | What if one share, or the banks, move | [market](market.md#t53-what-if-one-share-or-the-banks-move), [page](page.md) | cloud; the runs are **local** | gate B |
| T54 | The drift and the bend's number in steps of 0.01 | [measure](measure.md#t54-the-drift-and-the-bends-number-in-steps-of-001) | cloud; the runs are **local** | T52 |
| T55 | The pivot levels as marks | [page](page.md#t55-the-pivot-levels-as-marks) | cloud | T29, T20 |
| T56 | The bent rule judged by real prices, the night by a number of its own | [measure](measure.md#real-premiums-decide) | cloud; the runs are **local** | T52 |
| T57 | Days that turn: a test of the paths | [market](market.md#days-that-turn) | cloud; the run is **local**, with T21 | T20 |
| T58 | Days that turn, on the page | [page](page.md) | cloud | T30, T57 |
| T59 | The rule's own numbers follow the days | [measure](measure.md#the-numbers-that-follow-the-days) | cloud; the run is **local** | T56 answered |
| T60 | Prices eight at a time in the measuring | [measure](measure.md#prices-eight-at-a-time) | cloud; the proof is **local** | T56 built |
| T61 | NIFTY's rule tested on BANKNIFTY and FINNIFTY | [measure](measure.md#two-other-indices-test-the-bend) | **local** | T56 answered; before T13 opens 2024 |
| T64 | The paths ranked by how close the market runs to them, and the test of the ten closest | [market](market.md), [measure](measure.md) | cloud; the run is **local**, before gate A | T18 |
| T65 | The ten closest paths on the page, the market as candles | [page](page.md#t65-the-ten-closest-paths-on-the-page-the-market-as-candles) | **local**, before gate A | T26, T29; its numbers from T64 |

**The three gates:**

- **Gate A (T13):** the volatility rule passes marks A on the free days and on 2024. If not, the result is written down, the design comes back as a question, and nothing that rests on the rule is released. What may be built before it stands in lines 19 and 24.
- **Gate B (T21):** the paths, and the paths with prices, hold their ranges and edges over all days together (marks B and C). If they fail on the free days, no page is released: one of the ten variants fixed in the plan mends it, or it comes back as a question. If they fail on 2024, that stands and comes back as a question. A single group that fails (calm starts, say) closes only itself: its cloud carries a warning.
- **Gate C (T22):** one redraw with four charts fits its time budget on the server. If not, the number of paths priced or of charts redrawn at once comes back as a question, before the page is released. T22 times it beside a running sweep as well and holds the memory against What if's own row ([below](#memory-and-threads)).

**Before each opening of locked days** the places where the rule, or the paths, are expected to be weakest are written down outside the repository and told to the operator, together with every figure of those days that was seen before, from published papers for example. The answer is then held against what was expected.

**Pushes of the cloud agent:** after T11, after T40, after T20, after T25 and after T32. It works on `claude/strategy-space-work` from `main`, as [the board](../README.md#how-the-work-flows-the-operator-2026-12-11) says, and never needs the market data: every task is proven on made-up days.

**T33:** every check green, then on the test stack: a calm day, 1 February 2021 and 24 February 2022 played from 09:45, one day of September 2026 or later played from its minute candles and from its seconds and the two compared, and 20 September 2019 refused with its reason (no rule made only from earlier days exists before 2020), each figure on the page compared with the command's, and the operator tries it. **T34** settles two points more than [its own list](market.md#t34-over-the-nights) before a night is judged: whether the night's number brings the next morning's average premium home, and how the smile's tilt stands in the morning after a gap. **T35:** a release as usual, nothing running on live. Before it, one row is entered on live and on the test stack: the cash market's session from 1 December 2017, 09:15 to 15:30, once it is known what else reads the sessions; without it the clock misses the first ten months it may learn from. **T36:** the board's row, the decisions' states, passed or failed for each mark; the full reports stay outside git.

## Who does what

1. **The cloud agent** writes the code, the tests and the documents, on made-up days. It never sees a real result before the local session's report, and never guesses one.
2. **The local session** checks each push, lands it, runs everything that reads the server's data, writes the reports, puts the build on the test stack and compares.
3. **The operator** approves this plan, reads the reports at the gates, and alone decides about live.
4. **Still to be collected** by the local session, dates and lists alone: the days on which the heaviest shares publish their results, for the nights (T34), and the index's 50 shares with their weights as they were published at each time, for T53.
5. **Round after round, until every task is finished** (the operator, 2026-12-26). The local session watches `claude/strategy-space-work`. After each push it runs every check, reviews the mathematics and the ideas behind them on its own, without starting from the cloud agent's reasoning, fixes what it finds, runs what needs the real days, and pushes `main` with a report in `docs/engine/reports/`: what was checked, what was wrong and how it was fixed, each mark passed or failed, and what the cloud agent does next. The cloud agent rebases onto that `main`, reads the report first, and goes on. What was measured stays out of the report (ENG-31).

## How each task is built and proven

- One commit per task, subject `type(scope): what it does (E34 T?)`, the body the log, the last line `Task: E34:<the whole task id>` (rule 16). The whole id is the number and the name in the table above, without its marks and links: `Task: E34:3 The days, their locks, and the record of an opening`; T26 to T31 take the name of their heading in [page.md](page.md), such as `Task: E34:26 a chart with a cloud`.
- Tests first, each seen failing on its assertion; a guard that passes from the start is proven by breaking it by hand (rule 12).
- No comments in source, no `#[allow]`, every field wired, no `unsafe`, files under 400 lines.
- **What a run computes does not change.** `whatif/` is a module of its own that no run calls. No file under `backtest/`, `sim/`, `spec/`, `clock/`, `candles/` or `greeks.rs` may change a result; if one has to change, the work stops and asks.
- **The same bytes every time:** the same seed, day, minute, rule and past minutes give byte-identical answers, on one thread or on several.
- The [checks before pushing](../README.md#the-checks-to-run-before-pushing) are the board's.

### Memory and threads

`ssp-app/src/config/resources.rs` and [architecture](../../architecture.md#6-resources) §6 share out the app's memory, and What if has no row there yet. With T22 and T23 it gets one, so that no other row is broken in silence.

- **One pool of two threads for all What if sessions,** the newest minute first, one picture at a time. While it draws, the threads of runs and sweeps step back: a lower priority for them, their results the same to the byte.
- **The rule and the table of past minutes are held once** and lent to every session; the open day is the replay's own, never a second copy.
- **The table of past minutes is one file a year** (T14), so an evening writes the running year alone. Measured on the test server on 29 December 2026: the first scan wrote 1,693 days into 8 files in about 35 seconds, and the whole app, which rests at about 96 MiB, never stood above 155. So the job stays within the 96 MiB a system job has.

## Chosen by the builder

Each is the simplest that keeps the rules; say so in the report if one proves wrong.

1. **Rust, in `ssp-core`,** not the Python worker: the rule that is measured is then the very code that prices the page, through the one candle reader and the one Black formula.
2. **The dial's zero is "the smile moves with the index", its one is "each strike keeps its volatility"** (for small moves). So the published figure at 30 days, 1.4, reads the same on our scale. Beside it stand a **time dial** with the same two ends, for what the smile does while nothing moves, and a **drift**, for volatility that rises or falls with the hour by itself (2026-12-26, from the review of part 1 and before anything was measured: one dial had to stand for both, and time alone moved it).
3. **Nine forms of the rule are tried, fixed now:** three shapes, each with one dial, with two (a calm and a nervous start), or with one that grows with the size of the move. The third shape, a slope of its own, was added with the time dial (it was six): the first two lean on the smile's own slope and cannot hold a nearly flat smile whose volatility answers all the same. Nothing else may be tried without a new plan.
4. **Errors are counted in rupees and a dial is fitted in rupees,** since that is what is marked.
5. **The index's real move is fed in as the index itself** (the forward moves in the same ratio), so no later option price reaches a prediction.
6. **Volatility is counted per usual day on our own clock,** and turned into the yearly figure the app shows only where it is shown.
7. **On a path the rule starts once, at the minute the path starts,** because a path follows one past day to the close (ENG-55). With a form that changes its day on the way it starts again with each run of one to two hours. What volatility remembers from before is left to a second version.
8. **Beyond the last strike that traded, the smile is held level and the price is marked.** A fitted curve (SVI) is the first improvement to try, by marks C.
9. **A lock is opened once for each question:** once for the rule (gate A), once for the paths (gate B). Neither may be tuned on what the other showed. Two per-second days were opened by hand for study, 27 October and 22 December 2026, and count as read: no question judges them ([measure.md](measure.md#the-days-and-their-locks)).
10. **A what-if is a replay with a picture attached,** of a candle day or of a per-second day; the app replays both already. It takes the replay's clock, speeds, stream and limit; no second kind of session, no table, no migration.
11. **The cloud is sent as a grid of counts,** not as 2,000 lines: about 55,000 small numbers in place of 690,000.
12. **SENSEX draws from its own days** (from August 2023), so its groups are small and say so.
13. **A path that reaches one of the exchange's halts ends there,** marked as halted. What the market does after a halt is not imagined.
14. **A named extreme day is offered only for starts after it** (rule 6): a start in 2021 knows nothing of April 2025.

## The second stage, the strategies

Not planned yet; discussed after gates A and B, on real results. What the operator has said about it (2026-12-26): it highlights not only the market's two extremes but "the extremes for my strategy": the paths that hurt it most, the paths that suit it best, and the **turning day**, a path that runs far one way and comes back after the strategy has left. Which path that is depends on the strategy's own stops and entries, so it "should be centered around the strategy, not just put in there with normal day analysis". For the market alone the two extremes and the normal line are enough.

Its first topic is getting out at the price on the screen: in a fast market the spread widens, a stop fills at the next price or not at all. Bid and ask are held only since 1 September 2026, some 80 days with a handful of fast ones, and whatever is built on them says so where it is shown.

Nothing of it is built now, but nothing here may stand in its way: the same seed gives the same paths again, so two strategies can meet the very same market; any contract has a price at any minute of any path; bid and ask come from the measured table with their counts; the rule's version is kept with every picture.

## Out of the first version

Strategies on the scenarios; the monthly expiry; BANKNIFTY and the others; stocks; per-second paths; the live market (below); a jump model or Heston (the first upgrade to test is jumps, kept only if it clearly wins by the same marks); machine-learned generators; any chance beside a single path; an average profit over the paths, which would only repeat how calm our own paths are; tools for Claude's connection.

**On a live market, later** (decided by the operator on 2026-12-26; apart from the trial of line 24 no task here builds it, and it needs a plan of its own, a look at the server's load in market hours, and a yes): the 2,000 paths are drawn again once a minute, not every second; between two drawings the market is followed second by second, near which of the drawn paths it runs; and when the price crosses an edge or jumps hard they are drawn again at once. How hard is a number to be measured first. It says where the market stands in the cloud, not where it goes next.

**Later, after 2.0.0.** Thought of on the way and set aside, so that nobody tries them on days that have been read already. Each needs a rule of its own, written down before it is run:

- one number for how much of the usual smile's growth is laid on late on an expiry day, one for all places, tested on BANKNIFTY and FINNIFTY;
- the clock's memory chosen by whole hours in place of five minutes;
- the answer to a move as one power of the time left, in place of a number for each group;
- a usual smile that forgets old years, as the clock does;
- the mean of the last five readings of India VIX for the dice in place of one, if the picture is seen to jump in the first half hour;
- a word on the page about the options' forward beside the index after 15:00 on an expiry day.

**What it can never say:** which way the market will go; a chance for an 8% day; anything about an event the past does not hold; one option jumping while the index stands still, as SENSEX puts were reported to on 12 April 2024. The page says so in one place.

**What real markets do and the paths miss,** as far as we know it (the page's manual says the same):

| What | Where it stands |
| --- | --- |
| Something that never happened before | cannot be drawn from the past; the moves of 3%, 5% and 8% and the halts stand for it, without a chance |
| One option jumping alone, the index still | not shown; said on the page |
| Nobody to trade with: a price on the screen that cannot be had | spreads 3 and 10 times as wide can be switched on; whether an order fills at all belongs to the strategies |
| News from abroad or from one large share, minutes before the index moves | not seen; the options may know, so the page compares their expected move with the cloud's |
| New rules: another expiry day, new hours, a new settlement | old days come from another market; hence the lock from September 2026 and the check on every new day |
| A morning that goes on into the afternoon | real but small: a link of 0.09 between the move to 12:00 and the rest of the day (chance: 0.05), which paths put together from different days lose. Watched by mark B6 |
| Prices drawn on expiry day to the strike with the most open interest | looked for on 290 expiry afternoons, not found; watched by mark B9 |
| A large opening gap, or a strong first half hour, pushing the rest of the day one way | looked for, not found; they change its size, which the cloud uses |

## Decided by the operator on 2026-12-26

Each as recommended:

1. **The pass marks A to D,** in [measure.md](measure.md#the-pass-marks) and [market.md](market.md#the-marks-for-paths-and-prices), before anything is measured. Recommended: as written.
2. **What was measured stays off the public repository:** the dials, the spreads and the full reports live on the server and with you; the repository holds the method and, for each mark, passed or failed. Recommended: yes, since nobody has published these numbers.
3. **The picture:** the edges, the three lines, the first cloud kept as a thin outline and the edges of 60 minutes ago as a trace. Recommended: as written.
4. **A new module beside the engine** (`ssp-core/src/whatif/`), which no run uses. You asked to be asked before the engine changes (ENG-14). Recommended: yes.
5. **One session for Replay, Simulator and What if together:** opening one closes the other, as Replay and Simulator do now. Recommended: yes; the server's memory is counted for it.

Added by the operator later the same day, before anything was measured:

6. **A test every 30 minutes after the open,** 09:45 to 15:15 ("add a test every 30 minutes after the market starts"), in place of 09:45 with 11:45 and 13:45 beside it. What decides gate B stays the start at 09:45, one observation a day; the other eleven are shown apart ([market.md](market.md#the-marks-for-paths-and-prices)).
7. **The replay draws at every minute,** as line 10 above says; nothing changes.
8. **On a live market later:** a drawing a minute, the path followed every second, an early drawing at a crossed edge or a hard jump ("Out of the first version").
9. **The time left to the close** decides what is drawn, now said plainly in line 3.
10. **Both kinds of data,** the one-minute candles and the per-second days: line 16 above.

## Sources

The three saved reports hold the sources of the method. Added on 2026-12-26: judging a range only on days picked because they were extreme makes even a perfect range look wrong ([Lerch and others, 2017](https://arxiv.org/abs/1512.09244)); volatility goes on moving for minutes after a jump of the index ([a minute-by-minute study of the S&P 500](https://arxiv.org/abs/1810.12200)). The counts of fast days, the checks on run length, scaling, nights and edges were made the same day, from our own minutes of NIFTY and India VIX on free days only, or on simulated days where the text says so.

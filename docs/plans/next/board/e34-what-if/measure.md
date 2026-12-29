# E34, stage 1: how option volatility answers the index

T3 to T13 of [the plan](README.md). Nothing here touches the app's pages. **[p]** marks a number the plan proposed and the operator approved with it.

**The question.** NIFTY falls 1% in an hour with one day left. What does each option cost then? Two simple rules disagree widely, and nobody has published the answer for options with less than a week left. In the reports' made-up example a ₹4 put becomes ₹24.5 by one rule and ₹44 by the other. This stage measures where between or beyond the two the market really goes, and whether our rule predicts it better than both.

## Where it lives

`crates/ssp-core/src/whatif/`, a new module, and `ssp-app check whatif …` beside the other headless checks (`ssp-app/src/check_candles.rs` and `cli_candles.rs` show the pattern). It reads chain days with `candles::read::read_chain`, sessions and rates from the admin rows file as `check run` does, and prices with `greeks::implied_volatility` and `greeks::black76`. It adds no second reader and no second formula. [Why Rust](README.md#chosen-by-the-builder).

| File under `whatif/` | Holds |
| --- | --- |
| `days.rs`, `lock.rs`, `openings.rs` | the days, the locks, the record of the openings |
| `clock.rs` | the variance clock |
| `cut.rs` | one minute's forward and smile |
| `rules.rs`, `average.rs` | the two simple rules and the dial; the settlement average |
| `alone.rs`, `times.rs` | what time alone does to a smile: the drift, then the time dial |
| `told.rs`, `../greeks/lanes.rs` | what an option is told along its dials; prices eight at a time |
| `cells.rs`, `make.rs` | the judged options and their errors; the making of a rule |
| `marks.rs` | the marks |
| `laid.rs`, `laid_report.rs`, `day_parts.rs` | NIFTY's rule laid on BANKNIFTY and FINNIFTY; an expiry day by its parts |
| `later.rs`, `later_report.rs`, `right_rule.rs` | the days with 2 or more left, told by group; how often a right rule holds the marks |
| `own.rs`, `nights.rs`, `spreads.rs` | volatility's own part; the nights; bid and ask |
| `rule.rs` | the rule as a file, read by the page's engine |

## The days, and their locks

NIFTY's minute chains from 2018-10-10, SENSEX's from 2023-08-07, India VIX and the index in the same files. They hold trades, no bid or ask. Per-second chains with bid and ask start on 2026-09-01.

| Days | Use |
| --- | --- |
| Oct 2018 to 2023, 2025, Jan to Aug 2026 (the **free** days) | Making the rule, walking forward: each year is tested by a rule made only from the free days before it. 2018 and 2019 are for learning, so 2020 is tested by a rule that never saw a crash |
| **2024, whole: locked** | Opened once, after the rule is chosen. It holds 4 June and 5 August 2024 |
| **From 2026-09-01: locked** for the rule | The expiry setup changed (new hours in August, a new settlement on 7 December), and today's market matters most. Only spreads are made from it: on September and October, checked on November and December |
| Every new day from now on | Unseen by nature; checked by itself (T25) |
| **SENSEX, whole: locked** | An exam of whether NIFTY's rule carries over. Never used to make it |
| **27 October and 22 December 2026: read** | Opened by hand for study, the second one by the operator. Nothing is tuned on them, and no question judges them: a later opening names them `read_for_study` and leaves them out. The spreads count them like every day |
| **28 December 2026: for looking alone** (ENG-46) | The trial on a running day. No test reads it and nothing is judged or tuned on it, as with the two above. **Of 18 to 24 December 2026** the trial may read the index's minutes and India VIX alone, for the size it expects of the day: no option price of them, and no test reads them |

**What is held of a day.** A trading day is a weekday the holiday table does not list, or a weekend day its full sessions do.

- **`day_not_held`**: a trading day between the first and the last held one without a file. It is named, and so is every day it touches: the day after it, whose evening is unknown (`evening_not_held`), and each day whose way to its expiry crosses it (`path_not_held`), since the trading days left are counted along that way. The others stay as they were.
- **`short_session`**: a day is judged, and teaches the clock, only if at least half of its session's index minutes are held; of a per-second day the same.
- **The evening before.** India VIX of the evening is its last minute held, and it counts only near the close: in the last of the clock's five-minute slots, or after it, on a day mostly held as above. Otherwise the day after has `no_vix`. The index's close, from which the clock counts a night, follows the same rule, and in the months of the closing auction it is known only once the auction has ended; without it that night is `night_not_held` and the day keeps its slots.
- **`no_night_weight`**: a night on the way to the expiry needs at least 10 nights of its kind before the day, as the closing auction needs 10 auctions; with fewer there is no clock. One holiday's gap would otherwise be the weight of every holiday's night. A weight made of ten is a rough one all the same and can lie far from the true one. It is the same for every rule, and their order did not change with it; `exam.json` says so for the days from September 2026, whose auction weight rests on August alone.
- **A minute missing from the settlement average.** Inside the half hour whose mean settles the options, the mean so far needs every minute of it: with one missing the moment is unknown (`no_index`) from there to the settlement, for every rule alike. A minute is missing when the index has no value in it, not when it stands still.
- **`no_option_priced`**: a day on which no option has a price at both ends of any time is not counted as judged. Nor is one of whose options none had a dial, `pair_no_dial`.
- **`no_rule_for_its_year`**: a day that makes dials and tests nothing, because its year has no rule. So it is with 2018 and 2019 by plan: no rule is made for them, however many days stand before. (40 days of any one group would do for all, since a group without enough borrows its neighbour's, and 2018 has more than that with 2 or more days left.) **From 2020 on every year is a test year:** if one of them has no tested day, no mark is written (`test_years_without_a_rule` names it) and `--choose` chooses nothing, since the marks would stand without that year and not say so. The clock needs 200 index days with their hours and India VIX before the first chain day of 10 October 2018, so the index's hours have to be known from December 2017 on.
- A folder that cannot be listed stops the command, because its days would be missed unseen. File names that are no day's are counted (`files_skipped`).

**How many fast days there are** decides what can be proved. A **fast fall** is a day on which NIFTY's minute close stands 0.75% or more below its highest close of the 60 minutes before; a **fast rise** the same upwards; the night's gap is not counted. Counted on 2026-12-26 from the index alone, with 0 or 1 trading day left:

| | Free days | 2024 | From 1 Sep 2026 |
| --- | --- | --- | --- |
| Falls of 0.75% or more | 136 | 24 | 3 |
| Rises of 0.75% or more | 126 | 13 | 5 |
| Falls of 1% or more (shown beside) | 64 | 8 | 1 |
| Rises of 1% or more (shown beside) | 55 | 5 | 2 |

Of the free ones, 123 falls and 108 rises lie in the tested years; 2020 alone holds 51 and 45.

## The definitions

**A strike counts in a minute only if it traded in that minute:** its candle is present and its volume is known and above 0. Its price is that candle's close.

**The forward** F at minute t comes from put-call parity, as the app's own does (`greeks.rs`), with the repo rate in force, but not from one strike: it is the **median over the five strikes whose call and put lie closest** among those where both traded in the minute; with fewer than five, over those there are. Two last trades of one minute can miss the index by a point or two, and the median halves that error. No such strike: the minute has no smile. The command also reports how far the app's own rule, the closest strike alone, lies from it.

**The clock.** A usual day is worth 1. A day is cut into 5-minute slots from 09:15 to the last minute the index itself trades (`market_sessions`, segment `cm`: 15:30, 15:15 from 2026-08-03, 15:30 from 2026-12-07), and the nights are three kinds: ordinary, weekend, holiday. The weight of a slot or a night for a start on day D is the mean, **over the free days before D**, of (its move ÷ India VIX of the evening before)², all divided so that one day with an ordinary night makes 1. How much an old day counts in the shape of a day is [the memory of the clock](#the-memory-of-the-clock). Fewer than 200 days before D **[p]**: no clock, and the start is left out. In the months of the closing auction, 2026-08-03 to 2026-12-06, the index stands from 15:15 until the auction sets it between 15:28 and 15:30, and the options trade on through it: there the time from 15:15 to the auction's value is one slot of its own, **the closing auction**, since the index makes in one step what it holds back in that time. Its weight is made like every other, over the auction days before D alone; fewer than 10 of them **[p]**: no clock, `no_auction_weight`. Ten are half a month of auctions: the weight is a rough one, and it settles as the months go on. Locked days never teach it, so from September on it is August's. **A day on which the index stood still teaches it nothing:** no new level for 15 minutes on end, the exchange's shortest halt, or a file that lacks them. The whole move of the halt lies in one slot, and since the clock is a mean of squares, the two halts of March 2020 weighed on the slot at 10:20 for years. The day itself is judged. **τ(u)** is the clock left from minute u to the expiry's settlement, which in those months is 15:30; starts and the day's close stay with the index's last minute.


### The memory of the clock

(T47, `memory.rs`.) A mean over all earlier days holds only while days are alike. When more of the day comes to happen in the morning, such a clock goes on telling the old mornings for years. So the clock chooses, **at the start of each calendar year,** how it remembers: all days alike, or a day's weight halving with every 1,000, 500, 250, 125 or 60 held days. **The rule stands here, not a number.**

- **What is chosen by:** for each free day, S is the share of each of its 5-minute slots from 09:30 on in the day's own squared moves, and W the same shares as a memory told them **from the days before that day alone.** The day's miss is the mean over its slots of **S ÷ W + ln W**; small is good, and it is least where the shares are right. Only shares enter, so neither a wild day nor the level of India VIX outvotes a calm one, and each day counts once. From 09:30, because the opening is made of the night's news. From the index alone; no option price is read.
- **The year takes the memory with the smallest mean** over all scored days before 1 January; of equals the longer one. A day is scored only with 250 days behind it, and a year with fewer than 250 scored days before it takes all days alike. A day in which nothing moved, or with a slot in which nothing ever moved before, is not scored and is counted (`days_not_scored`).
- **What the memory changes** is the shape of a day and nothing else: the slots of a day together keep the weight they had against a night and against the closing auction, since nothing here has tested those. A year that takes all days alike has the clock it had before, to the byte.
- **No look ahead:** a year's choice reads only earlier years, and a day's weights only earlier days. A later day changes neither.
- `measure.json`, `time.json`, `spreads.json` and `exam.json` name under `clock.memory`, for every year: the memory taken, the days scored and not scored, the mean miss of each memory tried, and the shares of the five minutes from 15:00 (`averaging_opens`). Where two of them lie close, one day more can turn a year's choice; that is no fault, and the report shows it.

**Its proof:** on the index alone it was tried before it was built, twice, each time with code of its own: it told the days to come better than all days alike, over all days and on expiry days. On prices, T48. NIFTY's own free days are shown with it and judge nothing, since a look at them led to it.

**The settlement average** (`average.rs`). The rule of the date is `sim::settle::ProxyKind::on`: the mean of the index over [15:00, 15:30) until 2026-07-31 and from 2026-12-07 ([the exchange's circular of 15 October 2026](https://www.sebi.gov.in/sebi_data/attachdocs/oct-2026/1792079571420.pdf)), the last value of the closing auction between. Under the mean, a move in that window counts for the part of the mean still to come behind it: **a step at second s weighs ((end − s) ÷ (end − t))²** of its clock, with 15:00 in place of t while the window lies ahead. Inside it, with a share f still to come, m the mean so far and S the index: the forward is (1 − f)·m + f·S, and the volatility left is that of f·S over the clock left, weighed the same way. Were every minute as lively as the next, that would be a third of the window's clock; they are not: the first minute after 15:00 moves several times as much as the others, and it is in the whole mean. **So the slot from 15:00 to 15:05 is not spread evenly over its five minutes,** as every other slot is: each takes its share of the squared moves of that minute on the days before, weighed by the year's memory. The slot keeps its weight. It counts more before 15:00, when nearly all of its first minute is still to come into the mean, and less from 15:01 on, when that minute is gone. On a day that settles without a mean, as in the months of the closing auction, the slot stays even and teaches nothing here. Like the weight of the window it follows from the settlement rule and the index alone and fits nothing to a price; it stands since 2026-12-26, before the run that reads it. (Until 2026-12-26 this said a third for every window. The mistake was noticed when the first look at how real premiums melt on an expiry afternoon was laid beside this clock, before the proof or the rule had read a price; the operator allowed the correction the same day (ENG-35). The weight follows from the settlement rule and holds no number made from any price.) **A known remainder:** moves inside that half hour also run on in one direction, so the real means spread somewhat wider than the summed squares say; the clock leaves that out here as everywhere.

**The smile** at minute t: for each strike the option out of the money at F (a put below, a call above) gives its total variance w; σ = √(w/τ) is the move of a usual day it prices in; its place is **x = ln(K/F)/√τ**. Between neighbouring strikes that traded, σ is a straight line in x; outside the outermost the smile is unknown here. It needs two traded strikes on each side of F **[p]**. Reported with it: the **height** (σ at x = 0, read as `smile.rs` reads it), the **tilt** and the **curve**. The tilt is the slope at F of a least-squares fit **with a bend** over the strikes within two heights of F, and over the five nearest when fewer lie there (never fewer than four, since a smile needs two on each side). A straight line would read the bend as tilt whenever the strikes lie lopsided about F, and near an expiry they nearly always do: on made-up smiles with a known answer it misses by about as much as the tilt itself on an expiry afternoon, the fit with a bend by a seventh of that.

**The two simple rules,** from the smile at t to minute u, with F(u) = F(t)·S(u)/S(t):

- **M, the smile moves with the index:** σ(K) is the smile of t read at x = ln(K/F(u))/√τ(u).
- **K, each strike keeps its volatility:** σ(K) is the smile of t read at x = ln(K/F(t))/√τ(t).

**Two dials** stand between them, since the two rules differ in two things: in what they do when time passes, and in how volatility answers a move. A third number holds what neither rule knows: **a drift**.

**The time dial** c, from 0 to 1. The smile of t is read at ln(K/F) over √τ(u)^(1 − c)·√τ(t)^c. At c = 0 the smile keeps its shape while time passes, as in M; at c = 1 each strike keeps its volatility, as in K. It says nothing about a move, so it is the same for falls and rises, and it goes no further than the two rules themselves.

**The drift** g. Volatility can rise or fall with the hour by itself, against a clock that is made from the index's moves and not from premiums. The volatility read by a form is multiplied by exp(g · the clock gone from t to u), so g is told for a usual day: 0.1 is about 1% in an hour. It is the same for falls and rises, and M and K have none. Without it the dial of the answer takes the drift up on both sides and is then wrong on fast days, where the move is large and the time is not: on made-up markets with a drift of 3% an hour a right rule missed the marks in half of all histories and more. The report gives it with its range and says how many points of yearly volatility it is in an hour (a year being 250 usual days). **c and g mean something only together:** on made-up markets each takes over a part of what the other could say (with a drift and a true c of 0, c came out at 0.5 to 0.85), while the prices the two give together stay right. So neither is reported as a finding by itself, not even a c of 0 or 1 or a g of 0. It was added on 2026-12-26, before any real price was read, and **it is the last one: with it the definitions are closed.**

**The dial of the answer** d, in three shapes. M(c) is the smile of t read at x = ln(K/F(u)) over that root, K(c) the same with ln(K/F(t)):

- **A, a blend:** σ = M(c) + d·(K(c) − M(c)).
- **B, a height:** σ = M(c) + d·tilt·ln(F(u)/F(t))/√τ(t). For small moves d is the published "skew-stickiness ratio".
- **C, a slope of its own:** σ = M(c) − d·0.05·ln(F(u)/F(t))/√τ(t). A and B lean on the smile's own slope. If the smile is nearly flat and volatility answers a fall all the same, only this one can hold it. At d = 1 a move of one height over √τ(t) changes the height by a twentieth.

M is A with c = 0 and d = 0, K is A with c = 1 and d = 1. **Without a move no shape and no d changes anything,** only c and g do: both places are taken with the time of u. (The first draft read K's place with the time of t inside A. Then time alone moved the blend, and on an expiry afternoon the dial came out near 0 whatever the truth was.) Inside the averaging half hour the root carries the share still to come, and K's strike is taken as if the mean so far stood at the forward.

d has no limits: the search widens until its best value lies inside. "12% everywhere" is not an opponent, since it cannot even give the price at t. **An option is judged only if every rule can read it** from the smile of t, so that all are judged on the same ones; how many that leaves out is counted. A night, which only M, K and B show, takes every option those can read.

**A dial of its own** for a fall and a rise of the index from t to u, for each time u − t, and for each group of time left at t:

| Group | Starts |
| --- | --- |
| **last hour** | on the expiry day, from 14:30 |
| **0** | on the expiry day, before 14:30 |
| **1** | one trading day left |
| **2 or more** | shown apart, carries no mark (the 64 days with 5 or more left are too few for a group) |

**A dial rests on its own group first:** one dial on at least 40 different days **[p]**, a form with two dials on at least 100 **[p]**. With fewer than 100 such a form takes its own group's one dial, and only a group without 40 days takes its neighbour's; the file says so either way. With 0 days left there were 50 days before 2020, and 2020 holds 51 of the 123 fast falls: a higher limit would judge them by a dial made from other days than the installed rule's. On made-up markets a dial from 50 days costs 2 to 3% on fast days, a borrowed one that is off by half up to 18%. The last 30 minutes of an expiry day never make a dial: they are priced from the settlement average, and judged in rupees with the last hour.

**Nine forms** are tried, no more: shape A, B or C, each with one dial; with two, split at the median India VIX of its making days (a calm and a nervous start); or with a dial that **grows with the size of the move**, d = d0 + d1·|move in usual days|. In the daily figures India VIX rose 0.43 points for each 1% on small falls and 1.39 on falls of over 3%.

**Starts and times.** A start every 5 minutes from 09:20 **[p]**; after 1, 5, 15, 60 and 135 minutes, and at the day's close (the index's last minute).

**A judged option:** the strike's option out of the money at t, traded at both t and u and found in both by its strike (the list of strikes moves from day to day), at most 3% from F(t); those further out are shown apart. Its error is |predicted − real close| in rupees a unit. A day's error is the mean over its starts and options. On a fast day the judged start is the one whose next 60 minutes hold the largest fall (or rise), one start for a day; the real move is fed in, so choosing the day by its move is fair here.

**Making what time alone does,** first, for each time u − t and each group, falls and rises together, from a start every 15 minutes, with one dial of the answer for each side on a coarse grid. **The drift** comes first: g in steps of 0.1 from −1.5 to 1.5, beside every other c and in shape C alone, since which shape answers the move hardly matters to it. **Then the time dial** at that g: c in steps of 0.1 in each of the three shapes. Both take the least sum of daily errors, and all forms are then made with them. Each needs 40 days, like one dial. **The search for g is not widened:** its ends mean some 15% an hour every day, so a real g there says that something else is wrong. It is named (`drift_inside` false, and `drifts_at_the_edge` lists it). A c at an end of its search, 0 or 1, is named in the same way (`time_inside` false, `times_at_the_edge`) and judges nothing: where many lie at 0, the smile may change its shape as time runs, which no time dial can say. **With `--finer`** (T54) a third reading follows: g once more in steps of 0.01, up to 0.09 to either side of the year's own and never past the ends, at the c already found and in all three shapes. They are not searched together on coarse steps: tried so, c came out wrong wherever g lay between two steps. If the smile is nearly flat, c has little to say, and its range shows it.

**Making a dial:** the value with the least sum of daily errors over its making days, each day once. The search runs in steps of 0.05 where dials are likely (−1 to 4), wider outside it; a best value out there is searched again in steps of 0.05 between its neighbours. Its **range** is the middle 90 of 100 values found when whole days are drawn again at random, 2,000 times **[p]**, with a fixed seed.

**Choosing the form:** the least sum of daily errors over the tested years, at 60 minutes and at the close together, 0 and 1 day left. A form with two dials is taken over one dial only if their gain stays above zero in 95 of 100 redraws.

**The memory of the dials** (T50, `versions.rs`; the operator, 2026-12-26: ENG-37). How volatility answers a move may change over the years, as the shape of a day may. So the dials of the answer may remember as the clock does, with the same six memories, a day's weight halving with the judged free days after it. **The rule stands here, before the run that reads it:**

- **What is chosen by:** the daily errors that choose the form. Each tested year is priced by the rules that each memory makes from the days before that year. A year then takes, for each form by itself, the memory with the least sum over the tested days before 1 January; of equals the longer one. With fewer than 250 such days **[p]** it takes all days alike.
- **What the memory changes** is the weight of a day in the sum that a dial is searched by, and nothing else. How many days a dial needs is counted without it, the split at the median India VIX stays, and so do the time dial and the drift. They search on the grid on which all days alike settled, its gaps between −8 and 10 filled to steps of 0.25 **[p]**, so what all days alike give is the same with or without this.
- **Both versions are measured in one run and shown side by side,** each with its form, its three marks and its errors; the marks are the same. **All days alike is the rule that stands.** The dials that remember take its place only if they pass every mark and their gain over all tested days stays above zero in 95 of 100 redraws, as for a second dial. **Run on the free days on 26 December 2026: failed,** so all days alike stays.
- **What this can no longer prove:** the free days had been read before this was planned, so they cannot prove it by themselves; the locked days do, once. Nothing else about the rule's memory is tried on the free days after it.
- **Shown beside it, judging nothing:** one dial (`c_one`) made with each of the six memories, once anew at the start of each year and once at the start of each month, its errors by year, side, time and group.

**Volatility's own part** (T10): what is left after the rule, its drift included, as a ratio of heights and a difference of tilts, kept for every minute of every past day, since paths take it from the same past moment as the index's move; a minute without it is counted by its cause (`own_missed`). The step is the five minutes before the minute; for the figures alone also the 60 minutes after a start every five minutes. The report says what share of the change the index explains, at both, over all steps and apart for falls and rises: a rule that mirrors the two leaves nothing to see in their sum.

**Nights** (T10): from the last index minute of a day to 09:20 of the next session, the same expiry; the index's gap against the usual day's move, and the dial of the height, by kind of night and for falls and rises. Shown, not marked; T34 marks them.

**Spreads** (T11), from the per-second chains, both sides quoted: the spread as a share of the mid and in rupees, by |x|/σ (0 to 0.5, to 1, to 2, beyond), group of time left, and speed (the index's move over the last minute against the usual: below 1, 1 to 2, above 2) **[p]**. Each cell with its days, and once more apart for calls and puts and for minutes in which the index fell or rose. Made on September and October 2026, compared with November and December; they also settle which of these rows the page reads. The table ends with 31 December 2026, and a later day enters neither part. With 0 or 1 day left those months hold 1 fast fall and 4 fast rises, then 2 and 1: **the report and the page say so.**

## The pass marks

Fixed before anything is measured, with 0 or 1 trading day left, at 60 minutes and at the day's close; each holds at both. **Why these days:** there the two simple rules lie furthest apart, and nobody has published an answer for them. Days with 2 or more left have dials of their own and are shown with their errors, without a mark. The other times are shown. The operator settled them on 2026-12-26 (ENG-34), before any option price of the free days was read by the measuring, in place of eight older ones: "those 3 are fine", and "the market is asymmetric". So **falls and rises are judged apart, and neither pays for the other.**

**A. The volatility rule alone** (the index's real move is fed in):

| # | Mark | In numbers |
| --- | --- | --- |
| A1 | **Never clearly worse** than the better of the two simple rules | the sum of daily errors at most **5%** above the smaller of M's and K's: over all days, on fast days, and in every group of time left, time of day (start before 11:00, to 13:30, after **[p]**) and strike distance (below 0.5%, to 1%, to 3% **[p]**); each on falls and on rises by itself. A group judges with **20 different days** or more, else it is shown with its count |
| A2 | **Near options are priced fairly on fast days** | puts and calls up to 1% from the index, added together: predicted less real within **7.5%** of their real time value, fast falls and fast rises each |
| A3 | **Far options are priced fairly on fast days** | the options that pay for the move, 1% to 3% away: **puts on fast falls and calls on fast rises,** predicted within **10%** of the real sum; within **15%** without 2020, and within 15% without the two days that help it most, looked for on both sides: once without the two highest errors, once without the two lowest, and the result further from nothing counts. Calls on falls and puts on rises are shown with their ranges |

**An option that has settled carries no mark.** At the close of an expiry day the averaged index has settled it, every rule gives the same price, and the day says nothing about any of them. So the marks at the close stand on the days with one day left. That holds in the months of the closing auction too: the index then closes at 15:15 and an expiry day's options live until 15:30, so at that close they have not settled yet, but they carry no mark there, like every other expiry day's; what is left out is chosen by contract and time, never by result, and the report shows the settled ones apart (`option`). There is one set of marks, and its checksum stands in every report and in the rule.

**The last hour of an expiry day is judged by no mark.** At the close it has settled, and at 60 minutes its one start, 14:30, ends settled too. Its errors after 1, 5 and 15 minutes are in the report, and the page says that nothing vouches for the rule there. **Inside the last half hour the height itself cannot be read:** part of the settlement is known by then, and the volatility taken from what is left of a price of a few rupees comes out far too high, and higher by the minute. It decides nothing here, and no page shows it.

**Why these.** The older marks asked for wins over both simple rules, and where one of them is nearly right no rule can have those. A rule that is as good as the better one has not failed. A sum of prices on fast days is what a wrong answer cannot hide in. On 24 made-up histories in each of six markets the right rule passes all three in 92 to 100 of 100, and a wrong one in 4 at most; with twice the ordinary noise in the prices, 50 and 8. Judging every group on each side by itself costs a right rule 4 of 100 at most.

**What is not judged apart, on purpose:** the time dial c and the drift g are one for falls and rises, since they are what volatility does while nothing moves.

**The exams, after the rule is chosen:**

- **2024,** with 37 fast days, too few to split. **A1:** falls and rises judge together and each is shown, over all days and on fast days; its groups are shown with their counts and judge nothing (ENG-34: "only show them"), since in one year even a right rule fails one of so many in up to 17 of 100; a group far beyond the limit is named in the report all the same. **A2 and A3** keep falls and rises apart, since a miss on one could hide in the other, and fail only if **the whole range** of the sum, from 2,000 redraws of whole days, lies beyond the limit (ENG-34: "allow for luck"); they ask nothing without a year or without days. One year can support a result, not prove one alone.
- **SENSEX:** the same as 2024. Passed: SENSEX joins the tool. Failed: it does not, and NIFTY goes on.
- **From 1 September 2026,** against the mid where the spread is at most 10% of it **[p]**: shown with its counts, no mark, since 33 days with 0 or 1 left prove little. Worse than a simple rule there: a question to the operator before gate B is asked.

**D. The rule for failing:** the locked days are opened once for each question. What they say stands and is written down, pass or fail. A changed design needs new days.

**Budget, RBI and election days** (`market_events`) stay in every mark, and the report shows them apart as well.

Marks B and C, for the paths, are in [market.md](market.md#the-marks-for-paths-and-prices).

**Written down before any result is seen:** this file, as approved. And three expectations, to be found right or wrong in the report: near the expiry most of the answer comes in the first 5 minutes; for falls the dial lies above 1; on very large rises volatility rises too, as India VIX did on 20 September 2019 (15.3, then 14.6 at 10:50, then 16.8 at 14:30, with NIFTY up 4.3% within an hour).

## What time alone takes

**What it is (T40).** For a contract at minute t: its price at t less its price at a later minute u **if nothing moves**: the forward stands where it is, so does the settlement average that is still to come, and the smile keeps its shape in x (rule M, from which every dial starts), while our own clock and the calendar run on. It is worked out for any later minute: a quarter of an hour, an hour, 15:00, the day's close, tomorrow's 09:20, the expiry.

- **Worth now** is what the contract would pay if it settled at the forward; **time value** is the price less that. Both are measured from the forward, not from the index: the two can stand apart, most of all before a closing auction, and a contract between them would seem to have less than no time value.
- Until the expiry, time takes the whole time value. Whoever holds the option loses it; whoever sold it keeps it, if nothing moves. It is what a seller is paid for the risk that something does, so it is never called income.
- **It needs no dial at the money.** Further out the two simple rules part as time passes, since a strike then lies more heights away. The proof judges both there.

**The proof, fixed before any premium is looked at.** It reads the free days alone, with a command of its own, and opens nothing.

- Every free day with 0 or 1 trading day left, the two apart. **An expiry day has four parts:** 09:30 to 11:20, to 13:25, to 15:00, and to 15:15. It does not go to 15:30, since at the settlement every price is settled and the part would pass by itself. **The day before has two:** 09:30 to the close (15:30, or 15:15 in the months of the closing auction), and **the night,** from the close to 09:20. In four parts of that day time takes too little, 2 to 8% of the price: on made-up days a right clock came out as "not known" most of the time. The night takes more than the whole day before it, and the page shows it.
- For each part the smile is read from the real prices at its first minute and at its last. **The error, with the forward put back:** the contract is priced at the last minute with the forward of the first, once with the volatility the options really show there and once with the volatility predicted from the first minute. Rule M takes both at the same number of heights from the forward, rule K takes the strike's own. **Time's part** is the price at the first minute less the predicted one. Inside the settlement half hour the mean still to come stands at the forward, so the expected settlement does not move either.
- **Both are read through the same line.** Near a settlement the strikes lie wide against the smile, and a straight line between two of them reads a bent smile too high. So the first smile is read at the very strikes that the last minute's line runs through, and the same line is drawn between them. Without that, a right clock failed in 82 of 100 made-up histories from 15:00 to 15:15; with it the error is 0.02 at most. An option for which the first smile does not reach one of the two strikes is not judged, and is counted (`contract_outside_the_smile`).
- **Why the forward is put back.** Once the index has gone some way, the contract of the first minute no longer lies at the money and hardly answers to the clock, so an error in it shrinks while time's part does not. On a made-up market whose true answer is known, the same contract at both minutes passes a clock whose figures are 13% too large, and near a settlement it would forgive several times the limit. With the forward put back the whole error is read in every part.
- **At the money** (the call and the put of the strike nearest the forward) and **further out** (options out of the money, one to two heights from the forward at the first minute) are judged apart, by rule M and by rule K side by side. Judged is every option that traded at the first minute; whether it traded at the last one decides nothing, since that depends on where the index went.
- One day gives two sums: the errors, and time's part. **From them come two figures, since volatility answers a move and that answer is in every day's error:**
  - **Over many days:** the errors of all days over time's part of all days, as they went.
  - **Back where it was:** the same with the answer taken out. Over the days, each counted by its time's part: a constant, the size of a fall, the size of a rise and the square of either, in heights of the first minute's smile. The constant is the figure; what a fall and a rise add stands beside it.
- **Why both.** Falls and rises do not cancel: they would only if one answer mirrored the other. In a made-up market with a dial of 1.4 on falls and 0.4 on rises, a right clock reads 18 to 20% off over many days with 1 day left, and less than 1% back where it was. And where volatility goes nowhere in the long run, what it gains on the days that move it gives back on those that do not: then the first figure is right and the second is not. The square belongs to it, because such a market answers a large move by more than its size: without it the constant was twice as far from nothing as the truth.
- **What the second figure says, and no more:** what a premium loses when the index **ends where it is now, after its usual ups and downs.** Volatility answers every step on the way, so a day that goes down and up again has lifted it although it ends where it began. What an index that stands quite still would do, no real day can tell.
- **Trusted:** within 10% either way, with a range from 2,000 redraws of whole days that does not reach past 10% on both sides nor past 20% on either. **Failed:** beyond 10%, and the range does not hold nothing. **Not known:** everything else; so also a figure within 10% with a wider range. Each figure has its own outcome. Both limits of the range only refuse more as it grows, so a part never gains by being less certain. (An attempt that asked instead whether the range holds nothing refused 9% off with a range of 2 to 11% while −1 to 19% was trusted, and refused a right clock in about 11 of 100 made-up histories where this one refuses 3.)
- **What trusted says:** the rupees that time takes are right within 10%. It does not say that the clock is right: one that is 10% wrong is noticed in no part, and it takes 12 to 22% to reach the limit. The page uses these words. From 15:00 to 15:15 the weight of the settlement window as a whole cancels, so **that part proves the averaging and how the clock runs inside that half hour, and nothing about the rest of the clock;** the report says so beside it.
- **M is used.** K takes its place only if it lies nearer to nothing than M further out, back where it was, in every part, with 0 days left and with 1.
- **Two tries, both fixed before any price is read and both named in the report.** The first is the clock alone, as above. The second is what time does in the rule itself: **the time dial c and the drift g together,** since neither means anything alone, made by the rule's own two passes from the days with 0 or 1 day left of the years before. They are those of the group the part starts in and of the time ahead nearest to the part's length: 135 minutes for the first two parts of an expiry day, 60 for the third, 15 for the last, the close for the day before. The first year has none and the night has none (c and g are made inside the session), so there the first try stands alone. No figure of the judged days enters the second.
- Both tries are divided by the same thing, what the clock alone takes. Where volatility rises with the hours, clock and drift together take next to nothing, and an error in per cent of nothing says nothing; so 10% is the same number of rupees in both. Each try's own part of time stands beside it.
- **The page takes, part by part, the first try if it is trusted back where it was, else the second if that is, else it shows nothing.** A part that is trusted over many days alone is a question to the operator before anything of it is shown. M or K is settled by the first try and holds for both. With the second the figure is what a path that ends where it began loses in the simulation, and it says that volatility's own drift is in it; until the expiry time takes the whole time value either way. No third clock is tried on the same days.

**Shown beside each part, judging nothing:** the same contract at both minutes, the real forward fed in, over the options that traded at both, with their count and divided by what the clock takes from them (one that has moved out of the first smile is left out of this alone, `contract_moved_outside_the_smile`); how far the forward moved on the mean, and the first figure apart for the days it fell and the days it rose; and by rule M **the lean of the reading**: what the two lines still add to a bent smile once they run through the same strikes. It is worked out for each day from a smooth smile with the height, the tilt and the bend of its first minute, read at the strikes that traded. It is printed, not taken off; an option whose lean cannot be worked out is judged all the same and counted (`contract_without_a_lean`).

**Not chosen: hours in which the index hardly moved.** They are picked by their outcome. In such hours volatility tends to fall as well, so premiums lose more than time took, and the check would call a right clock wrong. They are counted and shown beside the proof (an hour whose every index minute is held, that ends within 0.05% of its start and never leaves it by more than 0.15%; the first one in each of morning, midday and afternoon), and judge nothing.

## After a fast move

**The question** (ENG-33, the operator, 2026-12-26): "during that extreme move's peak point, can those prices be reached again even after when the market cools down? Because theta decay will be in place for the premiums." What the page answers is in [market.md](market.md#t43-the-peak-and-what-it-takes-now). It rests on the price rule, and a fast move is where that rule can be wrong in its own way: in it volatility gives back on the way up what it took on the way down, while in a real market fear can stay for a while and then fade by itself. So the rule is asked once more, from the peak on.

**The check (T44), fixed before anything of it is measured:**

- **Days:** every free day with 0 or 1 day left that has a fast fall or a fast rise (as [counted above](#the-days-and-their-locks)); falls and rises each by itself.
- **Start:** the furthest point of the index since the move began, among the minutes that leave 30 minutes of the day. The move is found at the first minute at which it is fast, and begins at the close it is counted from, the last of the highest closes of the 60 minutes before a fall, of the lowest before a rise. The furthest point is looked for from 09:20 on, where the rule begins, and is the first of two equal ones; a move that is fast only in the day's last 30 minutes is counted as too late. This point is known only afterwards. That is allowed for judging a price, never for judging a chance.
- **30 and 60 minutes later,** the index's real way fed in: the real price of every option that traded at both minutes against the rule's, with the dials of the years before. After 30 minutes the rule has none of its own: they lie on a straight line between those of 15 and of 60, after 120 between those of 60 and of 135. **Puts after falls, calls after rises.** An option settled by then carries no mark.
- **Passed: near options (strikes up to 1% from the index at the start, on both sides) within 7.5% of their real time value, far ones (1% to 3% out of the money) within 10% of the real sum,** at both times and on both sides. The limits are those of A2 and A3, and the operator set them here again.
- **Why every fast day, and not those on which the index comes back to its furthest point:** on made-up days that happens on about one fast day in seven, some 15 a side, too few to judge. They are shown as examples, by the minutes since the peak.
- **What a right rule does here,** on made-up days (108 fast falls and 123 fast rises, 40 histories): it passes everything in 95 of 100 with ordinary noise in volatility, and in 30 with twice the noise, so a fail is a question and not a verdict. A rule that misses a cooling of 5% an hour is caught every time.
- **Shown, judging nothing:** two hours later (even a right rule passes that in 45 of 100 only), puts after rises and calls after falls, each sum's range from 2,000 redraws of whole days, and what is left over by the minutes since the peak.
- **What could be known at the time, side by side:** everything is read once more from the first minute at which the move was fast. The report puts the two next to each other and names them `known_only_afterwards` and `known_at_the_time`. Shown, judging nothing.

It reads the free days alone and opens nothing. **Run on 26 December 2026: passed on both sides,** and passed again with the usual smile in the rule. So neither form below is built. **If it ever fails** with a rule made later, the lines of the peak are not shown for that side, and it comes back as a question. The mend belongs to the rule, so it is settled before 2024 is opened (ENG-36). **Two forms stand ready, one number each,** made from the years before like every other:

- **a share of what volatility gained:** after a fall, the part of the last hour's gain that is lost again within a given time; nothing after a rise;
- **a passing part tied to the size of the move,** on both sides: each move adds to it, and it fades by half in a given time.

T44 names, for every fast day, the side, the size of the move in usual days, what volatility had gained (its height at the furthest point over that where the move began), and what is left over after 30, 60 and 120 minutes (the logarithm of the real height over the rule's). The program fits neither form: if the check fails, two people fit them from `peak.csv`, each with code of their own. **The form that fits this better by more than 4** (twice the log-likelihood) is built; closer than that, neither is, and that side's lines of the peak stay hidden. The reading is run on a made-up market without any cooling first, since it leans down by itself. If a form is built, marks A are read once more on the free days, and only then is 2024 opened.

## The bend grows as the time left runs out

Added by the operator on 26 December 2026 (ENG-38, T52): "going to further options the weight of volatility increases and near option works with the clock and as well as a less weighted volatility." The rule so far lets the smile keep its shape, or its place at each strike, as time runs (the time dial c). It cannot say that the smile itself bends more. This form can. It was written down before any price was read for it.

**The form.** From the smile at the start, with nothing but the time that has passed:

- **G = (time left now ÷ time left later)^q**, by the clock, the nights still to come counted in "left".
- **b**, the bend: the mean of the smile one usual move to each side of the forward, less the height. The cut reads it already; where the smile does not reach that far on both sides there is no b, the option is not judged and is counted.
- **volatility at x, later = height − (G − 1)·b + tilt·x·√G + (volatility at x, now − height − tilt·x)·G.**

So the bend grows by G and the tilt by its root, as they do where a market fears jumps of a fixed size; the money gives way by what the bend gains, so that one usual move away the two sides keep their mean. At the money the clock does nearly everything; the further out, the more volatility weighs, puts and calls each by the tilt. **One number, q, for 0 and 1 day left together,** from −1 to 2 in steps of 0.05. q = 0 is the rule as it is. For those days q takes the place of c; from 2 days left on, c stays.

**Only within a day.** Over a night the growth of the day before is dropped and G counts from the new day's own open, where it is 1. The bend then steps down at once from one evening to the next morning; how much it does so belongs to the nights (T34).

**Making q** from the shapes of two smiles of one day, never from rupees: a start every 15 minutes, 60 and 135 minutes later, no end in the settlement's last half hour. Each smile is read in its own height and divided by it, so neither the drift of volatility nor its answer to a move enters. The miss is the difference of the two shapes at every strike that traded, 0.2 to 2 heights from the forward, each weighed by its vega. A day's miss is the mean over its pairs; q for a year is the value with the least sum over the days before it, each day by the memory that would have missed least in the years before (`every_day_alike` until 250 days are scored), its range from 2,000 redraws of whole days. Shown apart, judging nothing: 0 and 1 day left, puts and calls, each length, three parts of the day, all strikes alike, the height taken off in place of divided out, each memory, the night by itself, and how far single strikes scatter around the smooth line through their neighbours, for 0 and 1 day left.

**The noise of single strikes** (last trades, ticks) stands in both smiles, and G multiplies that of the first, so it pulls q down: on made-up smiles by 0.1 where a strike scatters by 2% of the height, by more beyond. So q is made a second time with each miss divided by √((1 + G²)/2), the size that such noise alone would give it. That number does not follow the noise; it comes out up to 0.1 too high where the bend itself wanders. The truth lies between the two. The rule uses the first, which is the better one for telling a noisy smile from a noisy smile.

**What drops it, fixed before the run:** q for 2023, for 2025 and for 2026, each from the years before. If one reaches 0.25, the form is judged. If all three lie below it, and the number with the noise allowed for does as well, the form is dropped and the rule stays as it is: on made-up markets with real scatter so small a number never met the mark below. If only the second number reaches it, the answer is `not_known`, and the operator hears it so. NIFTY's free days make the number; they can stop the form and never let it in.

**What lets it in** was at first: options 1 to 3% away are missed by at least 10% less in 90 of 100 redraws, near ones no worse (the upper end at most +0.5%), puts and calls named apart, old rule and new on the very same options, with a count of those that only one of the two could price. By day ENG-43 has taken its place ([below](#real-premiums-decide)); the 10% is printed. On which days of which indices, and how they are counted together, is settled with the operator before any of them is opened.

**In the rule** (ENG-40, the operator: "Yes, all numbers"): `check whatif measure … --bends <bend.json> --rule <rule.json>` makes today's rule once more with the usual smile in it ([below](#real-premiums-decide)). For 0 and 1 day left each year takes the usual smile that `bend.json` holds for it, which rests on the years before; the drift g and the answers to falls and rises are searched anew beside it, from the same years before; c has no place there. A year without a usual smile keeps c. **The form of the answer is not chosen again:** it is the one of the rule named, which is what the operator said yes to. A `bend.json` without a usual smile is refused, and so is a rule that bends already. `measure.json` and `rule.json` name the checksum of `bend.json`; an exam and the check of the peak read such a rule on the same terms. Without the two flags every file is the same to the byte as before.

**What this is not:** a judge. The form was thought of, its number made and the marks read on the same free days. A good result there says only that nothing speaks against it; the days that have made nothing say the rest, 2024 last.

On made-up markets with the scatter volatility has from one hour to the next, a market that keeps its shape gives q = 0 back and never met the mark; q itself was found to within 0.05.

### Real premiums decide

(ENG-42, the operator, 26 December 2026: "Yes, let prices decide." T56.) The q above answers which number best foretells one noisy smile from another. That is not how fast the bend grows: the noise of the first smile is multiplied by G, so the least miss lies too low, the lower the noisier the smiles. And a rule that multiplies the bend it has just read multiplies that noise in each prediction, however right its number. On made-up markets a right number then made single predictions worse. So the rule takes the growth from the usual smile and leaves the smile it has just read as it is.

**The usual smile** is a table made from means, for each year from all days before it alike. It has twelve places: 0.5, 1, 1.5, 2, 3 and 4 usual moves below the forward and as many above, each in the smile's own height. At each place stands how far volatility lies above the height, as a part of it. Two numbers a place say how:

- **the gain**, how much that rises with each unit of the logarithm of the time gone, 0 and 1 day left alike. The twelve gains are those with which nothing is missed in the mean at any of the twelve places (below);
- **the level**, where it stands with one usual day left: the mean over the days, 0 and 1 day left each by itself.

Between two places it is a straight line, at the money it is nothing, beyond the last place it stays. A place that no day reaches takes its neighbour's numbers; without the places up to one usual move there is no usual smile. Each day's smiles are read every 15 minutes, on an expiry day until the settlement's average begins. The gains are told with a range from 2,000 redraws of whole days, solved each time, with the count of days, and once more for 0 and for 1 day left alone. It is a table and not a formula, so that nothing is claimed about places nobody looked at.

**The gains, at real strikes** (26 December 2026, changed before any premium was read for this form). As the expiry nears, the same strikes stand further and further apart in usual moves, and a straight line between two of them lies above a bent smile, most of all at the money. So a later smile looks flatter than it is, and gains read off each smile by itself come out too small: on a made-up market whose table is known, a rule with such gains missed a fifth to two fifths of the growth within one move and a tenth to a fifth further out, at the strikes themselves. The rule prices real strikes, where nothing is read between two of them. Therefore:

1. The pairs are those of the number below: a start and the minutes 60 and 135 later. L is the logarithm of the time left then over the time left later.
2. At each strike of the later smile that lies in the first one's reach stand two values, each over its own smile's height: the later smile's, and the first one's, looked up as many usual moves away.
3. A reading of either smile: the straight line through those strikes gives a height at the money; at a place, counted in that very height, the line's value over that height. So both smiles are read in the same unit, the one their strikes show. Without that a steep smile gives gains that are too large.
4. Missed at a place: the reading of the later smile less that of the first one. What a gain at a place does to each reading: the first smile is read once more with a roof of 0.01 on it, highest at that place and nothing at the places beside it and at the money, flat beyond the last place; the difference over 0.01, times L.
5. A day counts once, its pairs share it. The twelve sums over all days give twelve equations for the twelve gains.

A place that no pair reaches moves with its neighbour. With gains made so, the same rule misses at most some hundredths of the growth on those markets, whether the growth is round or has a corner at the money.

**The rule: volatility at x, later = today's rule without c + the usual smile later − the usual smile now,** both at the same x. Now it stands in the height just read; later in the height that the money keeps when it gives way, so that the mean of both sides one usual move away stays. A smile that is the usual one becomes the usual one of the later time; whatever a smile has beside it, noise too, goes along as it does today, once and not multiplied. Then come the answer to the move and the drift, as before. A smile that reaches one side less far is used like any other.

**The number by the mean** is told beside it and drives nothing. For each year, from all days before it alike, 0 and 1 day left together: the q with which the mean of the later bends is the mean of what the form above makes of the first ones, each bend as a part of its own height. The pairs are those above; a day counts once. Both bends of a pair are read through the same strikes: the first smile, bent by q, is looked up where the later one has a strike, and read as a smile of its own. So a strike that did not trade moves neither side. Where the bent smile needs a place just beyond the first one's last strike, its last piece is drawn on, so that no pair is left out because its first bend was read too high or too low. Noise falls out of both means. The range is from 2,000 redraws of whole days. Where the form leaves no height, as it does for large numbers and strong bends, a number is not looked for; a search that stops at an end says so (`inside`).

No premium enters the table or the number, so the premiums can judge it.

**What a pass is, fixed before the run** (ENG-43, the operator: "ok then average decides it then.", with the third condition; "Yes, 2%." for its limit further out). By day the usual smile enters the rule if all three hold:

1. further out, both parts of time that were asked for become trusted, the morning of an expiry day and the day before, and no part that is trusted without the usual smile is lost;
2. in at least 95 of 100 redraws of whole days the miss lies nearer nothing with it than without it, in each of those two parts and in the four further-out parts together;
3. single predictions do not get worse: the rupees missed after 60 and 135 minutes and at the close, whole weeks drawn again, are in 95 of 100 at most 0.5% more up to 1% away and at most 2% more 1 to 3% away, each by itself.

Why the average leads: the rule is made right on the mean, while rupees missed are least at the median, and every single price is noisy. A right growth takes away what is missed in one direction day after day and little of what single prices scatter. On made-up markets a right table met the third condition nearly every time, the same one turned round hardly ever.

**The first two** are read from time's part ([T40](#t40-what-time-alone-takes)), `with_the_bend` in `time.json`: the first try, the clock alone, once with the gain of the usual smile and once without it, all else the same.

- The smile of a part's first minute is taken to its last minute. The part from 15:00 on keeps the rule without it, since inside the settlement's average nothing of the kind is meant, and so does the night, which gets a number of its own (T34).
- The same options in both. An option that one of the two cannot read is out for both, and so is a year without a usual smile. All of them are counted.
- Judged by `over_many_days`, with the rule in use. `passed` or `failed`; `not_read` only where one of the two parts has no day at all.
- Shown, judging nothing: each part by year; how many times as large the gain would have to be for nothing to be missed, along a straight line (far from 1, the form points the right way with the wrong size); and that these parts are looked at for the third time on the same days (`looks`).

**The third** is read from `measure … --bends`, `beside_the_rule_named` in `measure.json`: the rule with the usual smile and the rule named, nothing that is settled, on the days with 0 and 1 day left of the years that have a usual smile, the same starts and the same options, with a count of those only one of the two could price. `passed`, `failed` or `not_read`. `a_tenth_less` says beside it whether ENG-38's mark is met, 1 to 3% away at least 10% less in 90 of 100 redraws; by day it judges nothing. Puts and calls, 0 and 1 day left, and each length are shown apart. The three pass marks of the price rule itself stand as they are and are read as always.

**Run on NIFTY's free days on 26 December 2026: all three passed,** and the three marks of the price rule with them.

Each of the two reports holds one half and names the other. What a pass is worth: these are the days on which the form was thought of. It says that the table, made from shapes, also fits the premiums; the days that made nothing say the rest: BANKNIFTY's and FINNIFTY's first (ENG-47, T61), 2024 last.

## Every day before the expiry

(ENG-54, the operator, 29 December 2026: "this engine is not just for dte 0 or 1 ... it should run on all days", "see what other (including everyday before expiry) days adds, and optimise it with backpropagation if required". T95.) The page prices options on every day of a week, and the marks judge the last two alone. From 2 days left on there is one group, "2 or more", with one drift, one time dial and one answer for a fall and for a rise, no usual smile and no mark. This section asks what those days add once they are told apart. Written before anything of it is run.

**What it is not expected to mend:** how wide the prices spread over the paths. The usual smile says where the middle of a far option moves as time runs; how far the paths' prices lie apart comes from what is lent to the height, the tilt and the bend on each of them. So a range too wide after this is no failure of the usual smile, and a range that fits is no proof of it.

**The groups:** **2**, **3** and **4 or more** trading days left; a day lies in one. The days with 0 and 1 left are not touched by anything here: their numbers, their marks and their files stay the same to the byte.

### First: what those days add

`check whatif later --rule <rule.json>` reads the free days of the tested years, **tells and judges nothing.** The rule named gives the **shared** numbers, those of "2 or more". Beside them stand each group's **own:** drift, time dial and the two answers, made by the very steps of the rule from the days of that group alone, of the years before; the form of the answer is the rule's and is not chosen again. A group with fewer than 40 such days takes the shared ones, and the file names it.

- **Missed, with both, on the same options:** in rupees and as a part of their time value, by group, length, falls and rises, below 1% and 1 to 3% from the forward, beside the two simple rules; and in how many of 100 redraws of whole days the own numbers miss less. Added up, the shared ones must give what the rule's own report has under `2_or_more`.
- **The three marks, as they would read** for each group, with both.
- **How often a right rule would hold them with so many days,** from the days themselves: every sum the marks read is set on nothing (A2 and A3: nothing missed on the mean; A1: as good as the better simple rule), whole days are drawn again 2,000 times, and counted is how often all three hold together. **A group in which that is 95 of 100 or more is judged by itself later on; else 2, 3 and 4 or more are judged together and each is shown.** The scatter of the days is all that enters it, so it can be read before the marks are.
- **What is missed in one direction** (predicted less real), with the shared numbers. The cells, for each group: after 60 minutes and at the close, falls and rises, puts and calls, below half a percent, to 1% and to 3%: 24; and after 60 minutes, falls and rises, puts and calls, by part of the day: 12. A day counts once in a cell, with the mean over its options, and so does their time value; the figure is the one sum over the other. A cell with fewer than 40 days is shown and says nothing. **Outside luck** is a cell whose range from 20,000 redraws of whole days, 999 of 1,000, does not hold nothing. With 108 cells a right rule has one outside in about 1 run of 10. No cell is added after this is written.
- **The last two days, year by year** (0 and 1 day left, each by itself; `the_last_two_days_by_year`): what the rule named misses in one direction after 60 and after 135 minutes, puts and calls, by part of the day, for each year of use, with the same sums, days and ranges. The numbers of a year come from the years before it, and falls and rises, or one year and another, can even out in a table of the groups. Added on 29 December 2026, before anything of this section was run. It judges nothing, no number is made from it, and it stands outside the 108 cells. Beside it, under `clock`, the file names the memory that the clock chose for each year, since a part of such a miss may be the index's and not volatility's.
- **By the hour before** (`by_the_hour_before` in each group, `the_last_two_days_by_the_hour_before` for 0 and 1): whether the rule's answer to a move goes with how lively the index has just been. The hour before a start is **calm, usual or lively:** the root of its summed squared one-minute moves, over what the option prices of the start expect of that hour by the clock, below 0.75, up to 1.25, or above. For each, after a fall and after a rise, after 60 and 135 minutes: what is missed in one direction, over all options up to 3% away, with the same sums, days and ranges. A start in the first hour of the day, or one with fewer than 50 moves behind it, is in none. Both limits were set on 29 December 2026 before the table was run. It judges nothing and stands outside the 108 cells; if the answer does go with that hour, a form for it needs a mark of its own first.
- **How the bend grows, by day and over the night.** The twelve gains of the usual smile ([above](#real-premiums-decide)), made for each group from its own days, and once more from the last minute of an evening to 09:20 of the next session, the same expiry, over the days left in the evening. If the bend rests over the night, the second are nothing while the first are not. Each with its range from 2,000 redraws and its days.
- **At the real forward** (`at_the_real_forward` in each group, `the_last_two_days_in_one_direction` for 0 and 1). The rule holds the gap between the forward and the index still, so what the forward gains beyond the index stands in the cells as if volatility had done it. The same options are therefore priced a second time with the forward that really stood at the later minute, by the same numbers, and told in the same cells; beside it `the_forward_beyond_the_index_s_move`, in points, by days left, after 60 and 135 minutes and at the close, after a fall and after a rise. Added on 29 December 2026, after the first table was read and before this one was run. No number is made from it and it judges nothing. **From then on the signs below are read from this table alone.** The paths take the gap from a past day and carry its gain along, so the rule gets no form of its own for it.

### Then: the usual smile

Only for 2 days and more, in two forms, made as for 0 and 1 day left: **one line for 2 days and more** (twelve gains shared by the three groups, a level of its own for each), and **each its own** (gains and levels). The first is the rule's; the second takes its place only if it misses at least 1 in 100 less in 95 of 100 redraws: the rupees missed after 60 and 135 minutes and at the close, up to 3% away, the three groups together, whole weeks drawn again. A group with fewer than 40 days before a year has no usual smile in that year and keeps the time dial; its days still count for the gains that the one line shares. With either, the drift and the answers of each group are made anew from its own days. The second form is judged on the forward as the rule has it, and told at the real forward beside it; where the two disagree the first stays. A gain is never carried over a night. Either is judged beside the shared numbers by the marks above, by the group or together as the count of the right rule says.

### Before a search: how much there is to gain

A sign says that a cell leans. It does not say that a search would gain by it. So before one is built, `check whatif later --rule <rule.json> --ceiling` measures the most that numbers which stand still could take away, into a file of its own, `ceiling.json`. Written on 29 December 2026 before anything of it was run; it chooses no number and opens no day.

**Two ways to take a lean away:**

- **The rule's own numbers, made again** (`numbers`): drift, time dial and answers, for each group from its own days and once for the three together (`2_or_more`), by the very steps of the rule. They are made, and judged, at the real forward: at the rule's own they would learn the climb of the forward as if it were volatility.
- **A shift by cells** (`shifts`), which knows no form: after 60 and 135 minutes and at the close, falls and rises, puts and calls, below half a percent, to 1% and to 3% each get the one shift of the price that misses least, in steps of half a hundredth of the time value the rule gives, up to 15 either way. Whatever stays the same inside a cell, in drift, tilt, smile or anything else, lies under it. `shifts_by_the_hour` splits each cell by the part of the day, and `numbers_and_shifts` puts the shifts on top of the numbers made again.

**Taught in two ways.** *By the other years:* each year is judged with what all the other years teach, those before it and those after it. A search that walks forward has fewer days to learn from, so it cannot be expected to gain more. *On themselves:* with what the judged days themselves teach, the year's own among them. Nothing that stands still can gain more there, but part of it is luck: one free number gives back about 0.8 ÷ the number of days of the mean miss. A cell or a group with fewer than 40 days teaches nothing.

**What is counted:** the rupees missed after 60 and 135 minutes and at the close, up to 3% away, each day alike, the three lengths added, as for the usual smile's second form; against the shared numbers, for 2, 3, 4 or more days left and for the three together.

**A search by gradient is built only if,** for one of these four, the numbers, the shifts or both together, taught by the other years and at the real forward, miss **at least 1 in 100 less**, and miss more than the shared ones in fewer than 5 of 100 redraws of whole weeks. 1 in 100 is what the usual smile's second form is asked for. The file says in how many redraws the 1 in 100 itself is reached. If none is, no search is built, and a lean that is left is told where the prices are shown. If one is, the search is judged walking forward, by 1 in 100 less in 95 of 100 redraws.

**Run on the open days on 29 December 2026: no search is built.** From 2 days left on one set of numbers stays, and the lean that is left is told by the operator's own notes on the page ([answers.md](answers.md#the-offer)).

Told beside it and deciding nothing: the same at the forward as the rule has it, whose difference is what the climb of the forward is worth; each length by itself; each cell's shift with its days; and the shifts, without the numbers, for 0 and 1 day left.

### A search by gradient

(Not built, by the count above. What follows is what it would have been.) Only if a cell of the table lies outside luck, with the usual smile in the rule, and there is enough to gain by the count above; else nothing is searched and the report says so. What it may move: the drift, the answers, the levels and the gains of these groups. What it makes small: a day's miss in one direction in a cell, as a part of that cell's usual time value, squared, and beyond three usual sizes no longer squared but straight, so that no single day rules it. Each number is held toward its neighbour group's by a strength chosen on the years before. The judge stays another: the rupees missed on the same options, unsigned.

**What a miss points to,** written before the table is read. One cell alone is told and mends nothing: among 108 a right rule has one outside in about 1 run of 10. **A sign is two cells or more of one group that lie next to each other and miss the same way:** the same side, and neighbours in time, distance or part of the day. Of the signs that stand with a group's own numbers:

| Which cells | What is looked at |
| --- | --- |
| near and further out, falls and rises, puts and calls, all to one side | the drift, and its form over the day |
| falls to one side and rises to the other, near the money too | the answer to the move |
| further out alone, puts and calls alike | the bend: the usual smile is the mend, and nothing else is tried before it is read |
| puts to one side and calls to the other, at every distance | first the forward: at one strike a call's miss less the put's is the forward's, whatever volatility does |
| the same further out alone, also at the real forward | how the tilt goes with the move |
| one part of the day alone | the hour, which has no number of its own |
| none of these, or two at once | the search by gradient over all of them together |

The night's weight in the clock is not among them: put otherwise it moves a price at the money by less than half a percent in 135 minutes, nearly in a straight line, and a group's own drift takes that up.

## The numbers that follow the days

The operator, 26 December 2026: "actively look for number that can be helpful and then optimize". Three of the rule's own numbers are made once a year: the drift g, and the dial d of the answer to a fall and to a rise. What has changed since, the rule learns in January. T59 lets them follow the days, and shows beside the rule whether that helps. Everything below was fixed before it was run on a price. **Run on the free days on 26 December 2026: failed.** The numbers made once a year stay, and what follows is kept as the record of what was tried.

**Answered on 26 December 2026: failed.** It does not take the rule's place and one of its marks fails, so by the words below it is left out: the rule keeps its numbers of the year, 2024 is walked without it, and nothing of it is tried again on these days.

**What moves:** for each kind of day (0, 1, 2 or more days left; the last hour of an expiry day takes the expiry day's) a step on g, one on d after a fall and one on d after a rise, beside the year's own numbers. One step for all lengths of time, whole from 60 minutes on; below that it grows in a straight line from nothing. The form, the time dial and the bend stay as the year made them. So every price is still made by the one rule.

**What a step is learnt from:** the heights at the money alone, no rupee. For each start of a day and the minute 60 later, before any settlement is averaged:

y = ln(the real height) − ln(the height the year's rule tells),

both read through the later smile's own strikes. Against it stand three columns: the clock gone, and how much the told height would move with d after a fall, and after a rise. A day counts once, however many of its starts can be read.

**How:** least squares over the days of that kind before, in closed form. A day's weight halves after h days of its kind, counted in trading days, so what was learnt also fades over days that are locked or were not read. A pull p, in columns brought to size 1, holds each step toward nothing. Two small sums are carried from day to day, and a day's own step comes from the days before it alone. The days before a year are all told by that year's rule, so the sums and the rule they stand on belong together. That rule was made from the same days, so at the start of a year the sums stand a little too quiet: that errs on the careful side.

**h and p** are chosen for each year from the years before it, by the misses in height: h of 3, 5, 10, 20, 40 and 80, p of 0.3, 1, 3 and 10. If none of the 24 pairs misses less than the rule as it is, no step is taken that year. If h is 3 in every year, the end of what was tried, the report shows it and it is followed no further.

**The judge:** the same days, the same options, the same three marks as the rule that stands, with which it is held in rupees over the same redraws as the version that remembers. **It could take the rule's place only if every mark passed and it missed at least 1 in 100 less in 95 of 100 redraws.** On made-up days whose numbers stand still it did so in 0 of 100 histories, on days whose numbers wander in 100 of 100. What it cannot tell apart is a number that really moves from a fault elsewhere at the money that changes over the years.

- **It was laid on the rule that stood once T56 was answered,** and was never judged together with the bend.
- **It failed, so it is left out,** as the memory of the dials was, and nothing of it is tried again on these days. 2024 is not asked about it, and `rule.json` holds nothing of it.

NIFTY's open days could stop it and could not have proved it, since the question was asked with them in view.

## Two other indices test the bend

(ENG-47, the operator, 26 December 2026: "yes set it up like that". T61.) NIFTY's open days could stop the rule with the usual smile and did not. They cannot prove it, since it was made with them in view. So the rule is laid on BANKNIFTY and FINNIFTY **as NIFTY made it**, before 2024 is opened: a rule that another index can still stop must not spend the one opening of 2024.

**Whose numbers.** A day takes everything from NIFTY's years before its own: the drift, the answers to a fall and to a rise, and the gains and levels of the usual smile, by today's rule and by the new one alike. Nothing is made, chosen or fitted here. Both rules are read from their files, and refused unless both were made on NIFTY, in the same form and from the same files, the one without the usual smile and the other with it. So nothing but the usual smile lies between them.

**Whose clock.** The index's own, from its own index minutes of the days before (T48), and the days left go by the index's own expiry, whichever day NIFTY expires on. India VIX of the evening before is shared.

**Who may say what, and on which days.** The dates stand in the code, and no flag moves them:

| Index | It can | Its days judge | Shown apart |
| --- | --- | --- | --- |
| BANKNIFTY | stop the rule and not prove it, since its options were read once before (T48): `stopped`, `not_stopped` | from 2019-01-18 to 2023-12-31, the days T48 read | the days from 2025 on |
| FINNIFTY | judge it: `passed`, `failed` | from 2022-10-19 to 2023-12-31 | its days before, and those from 2025 on |

- Either may also say `not_read`, where a condition had no day.
- A day of a year for which NIFTY has made no rule takes part in nothing and is named under `left_out` (`no_rule_for_its_year`): that is all of BANKNIFTY's 2019, since the first rule is 2020's.
- **Each index is read by itself.** Nothing is added to NIFTY's days, nor one index to the other. A day whose expiry NIFTY has too is counted once, in its own index. How many share NIFTY's expiry, have one of their own or are not known stands beside the counts, and the days with an expiry of their own are shown once more apart.
- What is shown apart bears no word of judgement: no answer, no outcome, no mark passed or missed.
- 2024, the days from 1 September 2026 on and SENSEX stay locked for these two as for NIFTY.
- With few weeks FINNIFTY can say no although the idea is right.

**What is asked,** with the numbers and the way of drawing days again that stand [above](#real-premiums-decide):

1. **time alone:** the first two conditions, read by the rule M as on NIFTY;
2. **single predictions:** the third one;
3. **no mark is lost:** the three marks of the price rule are worked out for both rules on the same days. One that today's rule meets on this index and the new one does not is lost. One that both miss is told and decides nothing, since the marks were set for a rule made on its own index.

One that fails is enough.

**The days are counted first,** and the counts told, before any option price is read: by index, kind of day, week and year, those that judge and those that do not. With `--count` the command ends there.

**Two tables beside it, which decide nothing,** `expiry_day_further_out`: options 1 to 3% away on expiry days, nothing that is settled, by when the interval starts: up to 11:20, up to 13:25, up to 14:50. Each row holds the days, the options, the mean real price, and for both rules what is left over on the mean (`left_over`) and how far off single prices are (`off_by`). The second table splits each row by how far the index moved from the start to the end, down and up apart: under 0.25%, 0.25 to 0.5%, over 0.5%. The measuring had no cells for the size of a move; these are its first.

## The search for a better form

(ENG-49, the operator, 27 December 2026: "We will test it on nifty first and actively look for better and options that actually can be good or better that my formula that we use now." T75.) The rule with the usual smile is the one in use, for NIFTY. This is how a better one is looked for. It was written before anything was computed for it.

**At most three, each with a reason from the market,** each alone on the rule in use and no two joined. The open days have been asked often, and the best of several tries looks good by luck more often than one try does. So the bar is higher here: where one candidate had to show something in 95 of 100 redraws, each of these has to show it in 98.

**1. The night weighs more the further out.** A gap over the night cannot be hedged, and a gap is what makes a far option pay. So a far option holds on the day before the expiry mostly the night's risk, which that day does not use up. The clock gives the night one weight for every strike.

- D is the weight of trading time left, N that of the nights to come, both by the clock; z is the distance from the forward in usual moves, at most 4.
- What is left for a strike: D + N · (1 + n·|z|). The volatility the rule gives for later is multiplied by the root of
  [(D′ + N·(1 + n·|z|)) ÷ (D + N·(1 + n·|z|))] ÷ [(D′ + N) ÷ (D + N)],
  D′ being D at the later minute, z the strike's distance at the later minute on both sides of the division. With n = 0, at the money, and with no night left it is 1, and the price is today's to the byte.
- One number n, from −0.2 to 2 in steps of 0.05: with |z| at most 4 the factor 1 + n·|z| is then never below a fifth, so what is left is above nothing also where the night is most of it. It is made for each year from the years before it: the one with which nothing is missed in the mean, further out, with 1 day left, in [time's part](#t40-what-time-alone-takes). It has a range from 2,000 redraws of whole weeks, and a search that stops at an end says so.
- *Its trace, on 2020 to 2023:* n lies above 0 in 98 of 100 redraws, and what it wins before a weekend or a holiday is more than before a week night. Without both, it is dropped.

**2. A part of the far premium is paid for a sudden jump.** A steady market hardly reaches a far strike in the time left, a jump does. The chance of a jump falls evenly with the time left, not faster and faster as the bell curve has it. No number is made.

- At the start each side's smile is held level beyond one usual move. What a premium is above the price that this smile gives is its rest, R, never below nothing; how often it would be is counted. R is kept by the logarithm of strike over forward, since a jump has a size of its own and does not shrink with the time left; between two strikes a straight line, beyond the last one level.
- Later: the price the rule gives with the level smile, and R at the strike's new distance times the time left then over the time left at the start, by the clock.
- At the start it gives the chain's own prices back. While a settlement is averaged R counts for the share still open.
- *Its trace, on 2020 to 2023:* it misses less on expiry day and on the day before, each in 98 of 100 redraws, and wins more in the last part of the day than in the first. Puts and calls are shown apart. Without the first it is dropped.

**3. The seller's margin sets a lowest price.** Whoever sells an option ties up money until it expires, and nobody sells below what it would earn elsewhere: margin of that day × index × the repo rate × calendar time left in years, the greater of it and the rule's price. No number is made. It needs the margin as it was published for each day; with a gap in that table it falls away, and nothing is filled in. **Before anything is read** it is worked out for how many of the judged options the lowest price lies above half of the real price at all. Fewer than 1 in 100: it can explain nothing, and it is dropped without a run.

**How each is judged:** by [what a pass is](#real-premiums-decide), the three conditions as they stand, against the rule in use in place of the rule without the usual smile, each at 98 of 100 where 95 stand there; the first asks that no trusted part is lost and that at least one part not trusted now becomes so. The same options in both, whole weeks drawn again.

- **First the trace, on 2020 to 2023 alone.** If it speaks against the reason, the candidate is dropped and no price of 2025 and 2026 is read for it.
- **If more than one passes,** the one that misses less over all options by day.
- **If none passes,** the rule in use goes to 2024 as it is, and nothing more is tried on these days.
- **2024 judges the rule in use** and a winner beside it, if there is one, only as far as its reason was the same before 20 November 2024, when the exchange's margin for short options on expiry days and the size of a contract changed. A reason that begins with that day is judged on 1 September to 24 December 2026 alone, once. That is about 16 expiries, so it can only be told, with its range, and does not enter the rule by it.

## The outputs

`--out <dir>` receives, written as a `.partial` folder and renamed when complete:

- `measure.json`: every dial with its range, its days, its group and whether it lies `inside` the search; every error by form, year, group, time and distance; every mark with its number and `passed`. That is the version `dials_of` names; `beside` holds the same of the other one, and `dials_memory` what each year took for each form, the gain by year, and the rows that are only shown. And what every report of these commands holds:
  - `commit`, the git hash as given, and `version`, the build's own;
  - `inputs`: `files`, `bytes` and `sha256`, one checksum over the names and sizes of the files (not over what they hold), and `admin_sha256`, the checksum of the admin rows file itself;
  - `left_out`: each reason with its `days` and their `dates`; `missed`: what was left out within the judged days, counted by name: a start or an end without a minute, an index or a smile, an option that traded at the start and not at the end, was not listed there or lay outside the smile, a frame the reader refused; `missed_on_days_that_only_make_dials` the same for the days that test nothing;
  - `clock`: its days, `left_out`, `nights_left_out`, `missed` and the `memory` each year took; `files_skipped`: file names that are no day's;
  - `nights_left_out`: each evening whose night could not be read, and why.
- `exam.json`, from an exam: the same, with the whole `opening` as it was recorded and the `rule` it judged (its checksum, version, form, commit, build and inputs), `admin_rows_are_the_rule_s`, its days, errors and marks. Asked again it differs in `opening` alone.
- `days.csv`: one row a day, side and time: the errors of M, K and the nine forms; `days_beside.csv` the same of the other version.
- `gaps.csv`: one row a day: the forward less the index at 09:20 and at the close. In the months of the closing auction the options look to it before the index moves; that gap is in the error at the close, the same for every rule.
- `own.csv`, `nights.csv`, `spreads.csv`. In `own.csv` a day older than every rule is read with the first rule there is, a later year's; its `rule_year` says so, and no figure counts it.
- `time.json` and `time.csv` from `check whatif time` (T40), with the same `commit`, `version`, `inputs`, `left_out`, `clock` and `files_skipped` as `measure.json`: every part with its days and its two figures, each with its range and its outcome, in both tries, which of them each part takes, and the pairs of c and g used, by year and group with their ranges; under `missed` what the parts did without, the second try's and the still hours' under names of their own, and every night that is not there by its cause; one row a day, part and place, with the figures by M and by K.
- `laid.json`, `laid.csv`, `time.csv` and `days.csv` from `check whatif laid` (T61), or `count.json` alone with `--count`: the head of `measure.json`, both rules with their checksums, the counts, the answer with its three conditions, the days that judge under `judged` and all others under `shown`; one row a day, place and side; the parts of T40 and the errors of both rules, a row each.
- `rule.json`, only from `--choose`: the chosen form and its dials **for each year of use**, each made only from free days before that year, with a version number; a rule never changes under its version, and a version this code does not make is refused. A dial that still lay at the edge of the search after its last widening, the third, is marked (`inside` false), and so is one whose drift lies at an end of its own search (`drift_inside` false as well). It keeps the commit, the build's version and the `inputs` it was made from.

**What was measured stays off the public repository [p].** The method and the marks are public with this plan; the dials, the spreads and the reports are not, since nobody has published them. `rule.json` is put into the app's data folder on the server (`/app/data/whatif/rule.json`, copies on both stacks) and read at the start: a file whose form, version or checksum does not fit is refused, and without one the What if page says "no rule is installed" and offers no start. The tests use a made-up rule. The full reports (what was asked, every mark with its number, the dials in a table, a worked example, what stays uncertain) go to the operator and stay outside git; the repository's report says for each mark only passed or failed. The admin's audit log notes each rule installed.

## The tasks

### T3: the days, their locks, and the record of an opening

`days.rs`, `lock.rs`, `openings.rs`. `free_days(calendar)` lists the chain days of an underlying with their trading days left (from the chain files' headers, `candles::calendar::chain_expiries`), leaving out every locked one. A locked day can be read only through `Opened`, a value that `openings::open(question, asked, record)` alone can make. The record is **one file for every question** (`rule_2024`, `rule_sensex`, `rule_quotes`, `paths_2024`, `paths_since_sep_2026`), named by `--openings` and not found beside the rule, since a copied rule would bring an empty record with it; it is made once, by hand, as `[]`, and a missing one opens nothing. Before `open` returns it writes the time, the commit and the build's version, the checksums of the rule and of the marks, and the `inputs` with the admin rows'.

- **The same question may be asked again,** and only with all of these as they were recorded: the answer is then the same, and a run that was cut off or could not read a file is not lost. Each attempt is written. Anything else about it changed: refused for good.
- **Everything that can refuse comes first:** the rule, the readiness of the days, every file it would read (opened, not read), the folder to write. It is also refused while a day is not ready for want of one admin row (`no_session`, `no_rate`), since the question would be spent without that day.
- **Two at once:** `.openings.json.partial` is made before the record is read, and only one can make it.
- **No day judged** is a failure: exit 1, no marks, no folder.
- **Before `rule_sensex` and `rule_quotes` are opened** two things are added, since the files of both still grow. The question and its record name the last day asked about; without it an exam that was cut off would be shut for good by the next day's file. And an opening is refused while a day it asks about is `day_not_held`, since the question would be spent without that day.

Tests: a locked day is absent from the list; reading one without `Opened` does not compile into any call (the reader takes `FreeDay` or `Opened`); a second opening with anything changed is refused, by name; two at once lose no record; a record is on disk before the first locked byte is read. Control: list 2024-06-04.

### T4: the clock

`clock.rs`: `Clock::for_day(past, day, sessions)` with `past` only days before; `left(u)`, `between(a, b)`. The past days' slots are kept as sums, so a day adds one row.

Tests: weights by hand on three made-up days; a day after D changes nothing; the slot after the settlement weighs nothing; the closing auction weighs what the auction days before give it, and too few of them is `NoClock` too; the averaging window counts a third when its minutes weigh the same, and otherwise each move for what is still to be averaged, second by second; the five minutes with which it opens by their own shares, by hand, on every day of the way that settles by a mean and on no other, the slot's weight and every other slot unchanged; too few days is `NoClock`; a day on which the index stood still for a quarter of an hour, flat or missing, is left out by name. Control: include D itself.

### T5: one minute's forward and smile

`cut.rs`: `cut(frame, clock, rate) -> Result<Cut, NoCut>`: F, the smile's points, height, tilt, curve, and why there is none (`no_forward`, `few_strikes`, `expired`). `Cut::at(x)` is `None` outside the traded strikes.

Tests: a chain priced from a known smile gives that smile back within a tick; a strike with volume 0 or an unknown volume is not read; a stale price beside a moved index changes the cut only if it traded; the forward is the middle of the five closest strikes, or of those there are; the tilt of a bent smile is its slope at F however the strikes lie. Controls: read `exists()` without the volume; fit the tilt without the bend.

### T6: the rules, the dial and the average

`rules.rs`, `average.rs`: `predict(cut, rule, to) -> Option<f64>` in rupees, for M, K, and A, B and C with their c, g and d; the average's forward and clock, before and inside the window, by date.

Tests: with no move only c and g count, and no shape and no d; g multiplies by the clock gone and leaves M and K alone; A(0, 0) = M, A(1, 1) = K; an option is read for every rule or for none; the reports' worked example (NIFTY 25,447 to 25,127, the 25,000 put: 24.5 by M, 44.5 by K, 33.6 by B at 1.4) within 0.2; an at-the-money option at 15:00 of an average-settled day is worth 58% of the plain formula's; a date in the auction months has no averaging. Control: price from the last point instead of the mean.

### T7: the errors, and the making of a rule

`alone.rs`, `times.rs`, `cells.rs`, `make.rs`: the judged options of a day, its errors for M, K and a grid of dials (kept as sums, so redraws cost no new prices), the drift, the time dial and the making by year, the choice of form.

Tests: on made-up years with a true dial of 1.4 for falls and 0.8 for rises the making finds both within their ranges, and the true c and g where the market keeps 0, 0.3, 0.6 or 1 of each strike's volatility and drifts by nothing, upwards or downwards; a market that drifts is missed by twice as much without g, its dials pulled apart; a market half way between M and K is held by A, a flat smile that answers all the same by C alone; a form with two dials asks its own group's one dial before any neighbour; a tested year's own days never enter its rule (its cells replaced by nonsense change nothing in its dial); the fast day's one start. Control: make with the year included.

### T8: marks A

`marks.rs`: the three marks from the kept errors (`errors.rs`), each with its checks: the set, the side, the number, its range, its days, whether it judges and whether it passed (`check.rs`); the limits in one place (`limits.rs`); redraws by `sweep::seeded::SplitMix64` with a fixed seed.

Tests: a made-up set for each mark that fails that mark alone; a loss on rises that falls would pay for; a group of 19 days and one of 20; each limit met and passed by a hair; far puts on falls and far calls on rises judge, the other two do not; 2020, and the two days that help most, taken out on either side of the sum, the worse result counting; an exam that judges both sides together and a price by its whole range; settled options, days with 2 or more left and strikes beyond 3% in no mark. Control for each: the comparison turned round.

### T9: the command, proven on a made-up market

`ssp-app/src/cli_whatif.rs`, `check_whatif.rs`: `check whatif measure --candles <dir> --admin <file> --underlying NIFTY --out <dir> [--choose] [--clock-all-alike] [--dials-remember] [--bends <file> --rule <file>] [--finer]`, and `check whatif exam --question <name> --rule <file> [--openings <file> [--open]] …`. Rayon over days, at most `--threads`; one decoded day a thread in memory.

`tests/unit/core/whatif/made.rs` makes chain days in memory from a known market: an index path, a smile with a true dial, a delay, noise, minutes without trades. The whole measuring runs on 60 such days and gives the truth back. In a second made-up market, whose truth is rule M, the made rule passes and rule K must **fail** all three marks. For the command itself, a small set of chain files: commit the day spec beside `tests/fixtures/candles/generate.py`; if its writer cannot run in the cloud, the local session writes the files.

Acceptance: byte-identical output on 1 and 3 threads; `exam` refused without the rule file; the exit code is 0 for a finished measuring whatever the marks say, and the JSON says which failed.

### T10: volatility's own part, and the nights

`own.rs`, `nights.rs`. Tests: the noise put into the made-up market comes back with its size, and with its link to the index's move; a night before a day whose expiry is another one is not a night of this option; a weekend, a holiday and an ordinary night go to their own kinds. Control: take the next session's nearest expiry.

### T11: spreads, and the exam against bid and ask

`spreads.rs` over the archive's per-second days (`archive::chain`, `view`), and `check whatif spreads --archive <dir> …`. Tests: a one-sided, crossed or empty quote counts in no cell but is counted; the speed reads only the minute before; the made table and the checked months never share a day. Control: read the next second.

### T12 (local): the free days

**Run on 26 December 2026: all three marks passed.** Run T9 to T11 on the server's candles under a memory cap, choose the form, write the report with every mark, keep `rule.json` for the openings. **If a mark of A fails here, the locks stay shut** and the report goes to the operator.

### T13 (local): gate A

**It waits for T61:** a rule that another index can still stop must not spend the one opening of 2024 (ENG-47).

**Before each opening** the places where the rule is expected to be weakest are written down outside the repository and told to the operator, with every figure of the locked days that was seen before from published papers or press. The report holds the answer against them.

Open 2024, SENSEX and the days from September 2026, each once; the openings' record goes into the report. Pass: `rule.json` is installed as version 1, and marks B and C are asked with it. Fail: decision D, and what stage 2 has built by then (ENG-46) lies unused.

**Shown with 2024, judging nothing,** and fixed here before it is opened: the further-out options of an expiry day by three parts of the day, their average and single prices, with and without the usual smile; and the same once more by how far the index had moved since the start.

### T40: what time alone takes

`still.rs` (the price if nothing moves, worth now and time value, from a `Cut` and the clock), `span.rs` (one stretch of time, by day or over a night: what the options show at its end against what was predicted), `decay.rs` (one day's parts), `verdicts.rs` (the parts over all days), `back.rs` (what is left when the index ends where it began), the command `ssp-app check whatif time`. Tests: by hand at the money and further out; in the settlement half hour the mean still to come stands at the forward; until the expiry time takes the whole time value; on a made-up market whose smile stands still every part is trusted, and one whose clock is a fifth too fast in the morning fails there and nowhere else; the expiry day's last part ends at 15:15; two sums by hand, their ratio and the three outcomes; what a fall, a rise and a large move add is taken out each by itself; a market that answers falls more than rises leaves a right clock untrusted over many days alone; a still hour is shown and judges nothing; the lean of a smooth smile by hand; the same bytes on 1 and 3 threads. Control: the same contract at both minutes as the judge; the settlement as the last minute; the index's own ratio in place of the real forward.

**The run (local):** beside T12 or after it, on the free days. The report says trusted, failed or not known for each part. **Once more with the rule that stands after gate A,** before [the page](page.md#t42-what-time-takes-and-the-greeks) shows any part: what it shows is what that last run trusts.

### T47: the clock that learns

`memory.rs`: `Memories::of(days, least)`, `of_the_year(year)`, `each_year()`, and the shape `Clock::for_day` takes from it. Tests: the weights of a halving memory by hand; a slot that did not trade changes no mean; the miss by hand, by shares and not by size; a market whose day changes is remembered shorter from the year after, one that never changes is not; too few scored days, equals, and a day that cannot be scored; a later day changes no earlier choice and no earlier clock; the day and the night keep their weight; a year of all days alike has the plain clock to the byte. Controls: read the year itself; let the shape carry its own level.

**The runs (local):** `check whatif time` and `check whatif measure` once more on the free days, with what each year took.

### T50: the rule's dials choose their memory

`make.rs` (`Making`: a rule from weighed days, for a year or up to a month), `search.rs` (the grid settled, as before, and the rules of every memory on it), `versions.rs` (the memories chosen, the two versions, the gain, the rows only shown). Two switches of `check whatif measure`: `--dials-remember` makes the remembering version the one that is kept, `--clock-all-alike` runs on the clock as it was before T47, so that two runs tell which part changed what; no rule is chosen on that clock.

Tests: the weights by hand; a market that changed is answered anew by a short memory and not by a long one; a month's rule knows the days before that month and no other; a year's choice reads the tested days before it alone, a later day changes none; too few days, equals, days further from the expiry; the version reads each form by its year's memory and leaves the simple rules as they are; the gain by hand, over all days and for each year; what all days alike give is the same as without the memories; the same bytes on 1 and 3 threads. Controls: count the year itself; let a day's age run the other way.

### T48: what time alone takes, proven on BANKNIFTY

The proof of T40, unchanged, on BANKNIFTY's own expiry days with **BANKNIFTY's own clock**, made and remembered from its own index minutes; only India VIX is shared, since BANKNIFTY has none of its own. It asks one thing: does a clock made from an index's own minutes work on a second index? BANKNIFTY stays out of the marks, the rule and the paths, and its days are locked where NIFTY's are.

**Both clocks in one run, for either index:** `ssp-app check whatif time --underlying <NIFTY|BANKNIFTY>` runs the proof with the clock of T47 and once more with every day alike, on the same days and options, so NIFTY's own free days can be read first. `time.json` holds the second proof whole under `every_day_alike`, with its rows in `time_every_day_alike.csv`, and under `clocks` the two held against each other (`two_clocks.rs`):

- **Day by day, and only the days on which the two differ:** on the others both miss by the same, and they tell nothing. Each part names both numbers, `days` and `days_apart`, for each year too.
- **The measure:** the part of the squared miss that the choosing clock takes away (`miss_less_by`), each day's miss by the time value its options had. Squared by day and not summed over the years, because a clock that is slow in some years and fast in others looks right in the sum. Its range is the middle 90 of 100 redraws of the days.
- **Three words:** `nearer` and `further` where the whole range lies on one side of nothing, `not_known` where it holds nothing.

BANKNIFTY's weekly expiries ended in 2024, so few of its days lie in the years in which the days have changed; `days_apart` says how many, and nothing about today's market is concluded from them. In the one opening of SENSEX the plan has anyway, the same is read with both clocks side by side, shown and not judging.

Tests: by hand on three days, one of them alike on both; a clock that is right against one that is wrong, the two turned round, two that are nearly the same, one against itself; on one made-up market a clock that ticks as it does against one too quick in the morning; BANKNIFTY opens its own files and India VIX, none of NIFTY's and none of a locked day; its clock has its own quick hour; every day alike is to the byte the clock that never tried a memory. Controls: NIFTY's clock for BANKNIFTY; count the days on which the clocks agree.

### T52: volatility weighs more the further out an option lies

`bent.rs` (the form), `bends.rs` (one day's pairs, and a night), `bends_made.rs` (each year's number, its memory, the answer), `bend_report.rs`, the command `ssp-app check whatif bend --underlying NIFTY --candles <dir> --admin <file> --out <dir>`, writing `bend.json` and `bend.csv`. It reads the free days with 0 and 1 day left, opens nothing and changes no rule. The rule with the usual smile and its judging are T56's.

Tests: q = 0 is the smile as it is read today, at every place; the bend grows by G, the tilt by its root, and the mean of the two sides one usual move away stays; nothing is said beyond the smile or without a bend; a made-up market whose smile bends by a number gives that number back in every slice; volatility that jumps about as a whole does not move it; no pair ends in the last half hour before the settlement or on another day; the night stands in no other slice; a year's own days never enter its number; the memory is chosen from the years before; a memory's days are trading days; the three years' answer at 0.25, below it, with a year missing, and where only noise may have pulled it below; the noise of single strikes is read back with its size, pulls the first number down and leaves the second; the same bytes on 1 and 3 threads. Controls: read the later smile in the earlier height; count the year itself; take the number of the year after.

### T54: the drift and the bend's number in steps of 0.01

(ENG-41, the operator, 26 December 2026: "do a finer search".) A step of 0.1 in g is about 1% of volatility in an hour and some 10% over a whole day, more than such a number needs to be off by to be seen in a price. `--finer` is a switch of `check whatif bend`, `measure` and `time`. With it q is searched from −1 to 2 in steps of 0.01, for every row of its report and for both of its numbers, and g by the third reading described above, in today's rule and in the one that bends alike. **Where the finer q and the coarse one differ, the finer one answers** whether the form is judged; that was fixed before either was made. The range told beside g stays the one of the first search, in its own steps. The reports name the step (`the_number_in_steps_of`, `the_drift_in_steps_of`). Without the switch no figure and no file changes.

Tests: the coarse steps are among the fine ones to the bit; on a made-up market whose drift lies between two steps the third reading comes nearer nearly everywhere, and c and both ranges stay; the drifts tried lie a hundredth apart, beside each year's own and never past the end; a bend between two steps is told closer; a fine number is read back as it was written; the switch is refused where no number is made; a report without it says nothing of steps. Controls: let the third reading choose c again; let it go past the end; take its range.

### T56: the bent rule judged by real prices

`usual.rs` (the usual smile from the days before), `grown.rs` (what a pair of smiles an hour apart has gained, and the gains solved over all pairs), `growth.rs` (the table and what it gains between two times), `bends_mean.rs` (the number by the mean; both in `bend.json` as `by_the_mean`), `bends_read.rs` (reads the usual smile back), `alone.rs`, `rules.rs` and `times.rs` (carry it), `check_whatif_bent.rs` (takes today's form: `measure --bends`), `bends_in_time.rs` with `span.rs` and `decay.rs` (time's part with and without it: `check whatif time … --bends <bend.json>`, in `time.json` as `with_the_bend`), `bends_beside.rs` (single predictions, in `measure.json` as `beside_the_rule_named`). The two tries read an option together, or neither does. Without `--bends` no file changes. The night's own number is T34's.

Tests, the usual smile: a usual smile becomes the usual one of the later time at every place; one usual move away the mean of both sides stays; a line between places, nothing at the money, the last place's beyond it; without a gain or with no time gone nothing is added; a gain is solved over the pairs of smiles an hour apart, at the strikes that traded in the later one, and a level is one for each kind of day; on made-up smiles that stand on real strikes the gains put in come back; a place no day reaches takes its neighbour's, and without one usual move there is none; each year has its own from the years before; other places and a report without one are refused; it comes back from the file as it was written. Of the rule with it: it reads every shape and both ways of reading a strike as the text says; the smile just read enters once; a made-up market that bends is missed by far less 1 to 3% away and no more near; one whose wings stand still while its middle grows is followed too; a year without a usual smile keeps today's rule; the form is the named rule's; one flag without the other is refused; an old `rule.json` reads and writes as before. The number by the mean: a made-up market gives its number back, and nothing where the smile keeps its shape; volatility that jumps about leaves it inside its range; a year's own days never enter; a day counts once; a later smile that does not reach far enough is counted; the crossing of nothing by hand, and each end of the search named. The judging: passed and failed by hand, one asked part not trusted, a trusted part lost, a gain that only luck gives, the four parts together; a market that bends is missed by far less with its gain and by more with the gain turned round; both tries hold the same options and the same time; single predictions on both sides of both limits, and the tenth that judges nothing; a week drawn whole; nothing settled is judged; an option only one can price counted; `time.json` and `time.csv` without the new parts are to the byte as before; the same bytes on 1 and 3 threads.

Controls: draw the line through all days at once; mix the levels of 0 and 1 day left; let the money stay where the wings rise; add the usual smile later without taking off the one now; let the year itself in; leave a smile undrawn past its last strike; count a day by its pairs; search c beside the usual smile; forget the redraws, the lost part, the four together; turn the gain round; bend the last part too; draw days in place of weeks; judge what is settled; let the near ones lose; take one limit for both.

### T59: the rule's own numbers follow the days

`following.rs` (what a day tells, the sums, the choice of h and p), `equations.rs` (the small system, taken out of `grown.rs`), `followed.rs` (the rule with its steps, and the comparison), `Rule::stepped` in `rules.rs`; `check_whatif_follow.rs`. A switch of `check whatif measure`, `--follow`: `measure.json` then holds `numbers_that_follow_the_days`, with h, p and the misses in height of each year, how far each number moved by kind of day (the middle and the largest step), the marks, the errors, the comparison over all days and by year, and `may_take_the_rule_s_place`. Without it no file changes, and with it nothing else in the report does. It reads the days twice more.

Tests: on a made-up market a rule with three wrong numbers is told what each of them lacks; a pair that ends in the settlement's average is not read; the first steps by hand, with their pull and their weights; numbers that change are followed, numbers that only scatter take no step; a step knows the days before alone, h and p the years before; a day counts once, one that was not read counts for nothing, and what was learnt fades over a gap; a step below 60 minutes; a market whose answers changed is missed by far less, one that stays keeps its rule; the place is taken only with every mark and 1 in 100 less in 95 of 100; the same on 1 and 4 threads. Controls: let a day learn from itself; let the year choose; mix the kinds; forget the pull, the fading, the straight line; count by pairs; change the ways over.

### T60: prices eight at a time

<a id="prices-eight-at-a-time"></a>The measuring asks for each option's price at hundreds of dials. Two steps, a commit each:

1. **What hangs on the option alone is worked out once an option,** not once a dial: `told.rs`. Every shape of the rule is a straight line in its answer, times what volatility grew by itself. The stretch of a place over the time gone is worked out once a pair, and where a dial lies between two nodes once for the three shapes. Nothing changes, not one bit of a report.
2. **Prices eight at a time** (ENG-45, the operator, 2026-12-26: "yes, add the eight at a time pricing now."), `greeks/lanes.rs`: the one formula written a second time, in safe Rust and plus, minus, times, divided by alone, with an exponential of its own; where an option lies is handed in, so it needs no logarithm. So it gives the same bytes on every processor and at every width. A stored number may change in its last digits, this once and before a rule is chosen. **It stands if every choice stays the same** (form, dials, drift, memory, marks) **and no figure moves by more than a millionth of itself.** `greeks::black76` and every other caller stay as they are. **Both steps passed** on the free days.

Every price hangs on its own option and volatility alone: the same bits beside others and by itself.

Tests: what is told once for all answers is to the last bit what each answer alone is told, in the three shapes, with the usual smile and without; what is missed at every dial in one go is what each dial's own rule misses. For the second step: the two formulas against each other over strikes, times and volatilities, calls and puts, with a rate above nothing and inside the half hour that settles; a rest of fewer than eight; a volatility not above nothing; the same on 1 and 4 threads. Controls: leave out what volatility grew by; swap the tilt and the way gone; read a dial between the wrong nodes.

### T61: NIFTY's rule tested on BANKNIFTY and FINNIFTY

`laid.rs` (who judges and when, the two rules of one making, a day under both, the three conditions), `laid_report.rs` (the counts, what is judged and what is only shown), `day_parts.rs` (the two tables, for any two rules, so that another command can ask for them), the command `ssp-app check whatif laid --underlying <BANKNIFTY|FINNIFTY> --rule <today's rule.json> --new-rule <the rule.json with the usual smile> --candles <dir> --admin <file> --out <dir> [--count]`. `days.rs` knows FINNIFTY; no other command takes it. The conditions are counted by the code that counts them on NIFTY (`bends_in_time.rs`, `bends_beside.rs`, `marks.rs`), and no file of another command changes.

Tests: a day takes the numbers of its year's rule and neither the year's before nor the year's after; a day without a rule or without a usual smile is left out by name; the usual smile is read back by the days it was made from, since a dial that borrows the days of another group holds that group's; rules of another index, of two forms, of other files or the wrong way round are refused; a market that bends is told nearer by the new rule in every table; a mark that only the new rule misses is lost, one that both miss is not; one condition that fails is enough, one that could not be read says so; the first and the last judging day of each index; days outside them change no answer and no figure of the judged ones, and bear no word of judgement; a day whose expiry NIFTY has is counted once; BANKNIFTY never says `passed`; the clock's quick hour and the days left are the index's own where NIFTY's differ; the days are counted with every chain cut off after its header; no locked day is opened; an interval belongs to the part it starts in, and one that ends settled to none; the two tables hold the same options as single predictions do, a day counts once; no flag moves the days; the same bytes on 1 and 3 threads. Controls: the year after's numbers; NIFTY's clock; NIFTY's expiry; the two rules turned round, in each table; let the days before judge; count a shared day twice; call a mark that both miss lost; leave the words in what is shown; read the prices to count.

### T44: after a fast move, the premium against the rule

`fast.rs` (the move, its beginning and its furthest point), `between.rs` (the dials between two measured times), `after.rs` (the errors 30, 60 and 120 minutes later, and what is left over), `after_report.rs`, the command `ssp-app check whatif peak --candles <dir> --admin <file> --rule <file> --out <dir>`, writing `peak.json` and `peak.csv`. NIFTY alone. Each side reads `passed`, `failed` or `too_few_days`, the last where one of its four sums rests on fewer than 20 days.

Tests: on made-up days a move of 0.75% within 60 minutes is one and a slower one is not, and the night's gap is not counted; the furthest point is the first of two equal ones and leaves 30 minutes; on a market whose truth is the rule every sum passes; one whose volatility cools by 10% an hour after the peak fails on both sides; an option that did not trade at the end is counted and not judged; a day that comes back to its furthest point is listed with its minutes; a year's own days never enter its dials; the same bytes on 1 and 3 threads. Control: start at the day's furthest point before the move began.

**The run (local):** on the free days, after T12 and before gate A, since a volatility that cools would belong to the rule, and 2024 judges the rule once.

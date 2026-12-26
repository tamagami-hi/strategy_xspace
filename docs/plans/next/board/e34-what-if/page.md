# E34, stage 3: the What if page

T26 to T32, T42, T46, T55 and T58 of [the plan](README.md). **[p]** marks a number the plan proposed and the operator approved with it.

**The operator, 26 December 2026:** charts first, the spot on top; below it as many as wanted, on one long page that scrolls; on each the premium of a call or put, the at-the-money straddle or an IV, as chosen; the option chain too; the cloud, both extremes and the normal line set apart, and the real day beside them.

## Written before the gates, released after them

(ENG-46, the operator, 26 December 2026.) The page and its routes may be written before gates B and C, to be looked at. Until both are passed:

- they live **on a branch and on the test stack only;** nothing of them is on `main` or in a release;
- **every picture says "Not tested yet",** the spot's and each chart's, in the picture itself and not only in a line above the page. The words come with the answer of the server and go only when the installed rule says that the paths have passed;
- no percentage, no count at a level and no premium after a turn is shown, as below;
- no gate, no mark and no test falls away. If a gate fails, the page waits or changes with what comes back.

## Where it stands

A page of its own, **What if** (UI-32: two words, no hyphen, wherever the app shows it), at `/what-if`, in the side menu's group with Replay and Simulator, directly below Build (UI-29). The group itself comes earlier, with E36; this work adds the third entry, its icon, its place in the search and the breadcrumbs. The home page and the replay do not change, but a replay, of a candle day or of a per-second day, gains one link: "What if, from this minute".

## From top to bottom

1. **The question, one row that stays at the top while scrolling.** Underlying, day (only days `offer` allows; an expiry day marked as everywhere, [dashboard](../../dashboard.md) §2, rule 13), **the data where a day is held both ways: minutes or seconds,** minute, **Start**. Then the replay's clock: play, pause, step a minute, speed, and the day's bar. Beside it the minute the picture stands on, and how many minutes were left out; on a per-second day also where the price stands among the paths at this second, counted from the lowest: "near the 80th path of 2,000". A place, not a chance.
2. **The lines.** What each line is, in words: "Lower extreme: the path nearest the lower edge". A choice to add **one** more line: an ordinary day, a target ("reaches 25,127 by 12:00"), a move by the close, or a named extreme day. **Draw again** takes a new seed.
3. **The spot.** The real price as candles up to the picture's minute. From there the cloud, darker where more paths run; the two edges and the middle; the three lines and the added one, each named at its right end; the first cloud of the day as a thin outline; the edges as drawn 60 minutes ago as a trace over the minutes that came since. Under it the table of the lines: close, change, lowest, highest, largest hour, and the start's at-the-money straddle at its highest, its lowest and at the close, for each line and the real day. Switches: cloud, outline, trace, and **the whole real day**, off at first. That switch reaches the drawing only: the page reads the real day from the replay's `series`, never through the what-if.
4. **The charts below,** opening with the at-the-money straddle and the at-the-money IV. Each has the same parts as the spot, for its contract. **Add a chart** stands at the end; a chart can be moved up or down and removed. There is no limit. **One pointer** runs through every chart at the same minute.
5. **India VIX beside the spot,** as a chart that may be added like any other: the real one only. No line is drawn for a path, and the chart says why: it is a 30-day number made from expiries the tool does not price. The at-the-money IV of the nearest expiry is there instead.
6. **The option chain at the pointer's minute,** on the line chosen (lower, normal, upper, added, or the real day up to now): each price with its price at the start. A press on a price adds its chart.
7. **Why the price moved,** for the contract chosen, in rupees and as bars, by [the forces](market.md#the-forces-in-rupees): the index, with gamma named inside it; the time; volatility; the smile; the futures gap. On a line they add up to the price to the paisa and nothing is left over. On the real day one bar more stands beside them, **"not explained"**: the real price less the rule's. After 15:00 of an expiry day the real day's time and volatility are one bar.
   Beside the contract stands **what time alone takes** ([measure.md](measure.md#what-time-alone-takes)): its price split into worth now and time value; what goes in the next 15 and 60 minutes, by 15:00 and by the expiry, and with 1 day left by today's close and by tomorrow's 09:20; in rupees, for a lot and as a share of the time value. Always beside it the other side: the move, up and down, that makes it good. In the contract's chart a thin dashed line, "if nothing moves"; along each line of the picture, time's part so far. And a small table of the Greeks (T41), for the picture's minute and for each line at the pointer's minute. All of it for one contract or the at-the-money straddle, never for a whole strategy: that is the second stage.
   After a fast move **the peak** stands there too ([market.md](market.md#t43-the-peak-and-what-it-takes-now)): the contract's highest price since the move began, with its minute and the index then; the index level it takes to see that price again, new at every minute; and where the premium went since, in three parts that add up. For the buyer and for the seller, the bad case as plainly as the good one. In the contract's chart a thin line at the peak, in the spot's a thin line for the level it takes, which moves away as time passes. The day's highest price stands beside it in small type.
8. **Priced in against what came,** for each line and the real day: "this path moved 1.4 times what the options priced". No average over the paths is offered anywhere. At the start it also says what the options expect beside what the cloud holds: "The options price ±0.8% to the close, half of the paths stay within ±0.5%", with a warning when the two lie further apart than on 95 of 100 past days: then the options know of something history does not.
9. **Days that turn** ([market.md](market.md#days-that-turn)): how many of the 2,000 paths fall hard and come back, and how many rise hard and fall back; beside each, how many past days did the same from this hour. For the at-the-money put and call of the start and for each contract with a chart, on those paths alone: the price now, at the path's own low or high, and at 15:15 or the settlement, the middle one and where 90 of 100 lie. The low comes at another minute on each path, so the block says when, the middle and 90 of 100. Fewer than 100 such paths: the count alone. No premium after a turn stands there until B11 has passed.
10. **The smile** at the start and at the pointer's minute, one over the other. Inside the last half hour of an expiry day neither it nor the at-the-money IV is shown, in any chart ([measure.md](measure.md#the-pass-marks)).
11. **The table** of index moves against volatility moves, every cell priced.
12. **What this rests on:** the drift and both dials for this start with their ranges and days, and for each price on a line what it would be at both ends of that range; the usual smile's gains for this year, with their ranges and days; **to which side the rule's prices leaned on past days,** by days left and after falls and rises, read from the report installed with the rule and never written into the page; how many past days the cloud draws from; the tool's own record ("Since 1 September 2026: 80 days, the real price closed outside the edges on 1"); what the tool cannot show.

**No percentages** stand on the cloud, the edges or a line until marks B and C have passed; afterwards what may be shown comes back to the operator as a question.

**Two questions go to the operator with the page's design:** which percentages, if any, may be shown once B and C have passed; and whether the Greeks' step in volatility (T41, T42) is one point of the yearly figure or a usual change until the chosen minute, beside a usual move of the index in the same time.

## Words

The page's sentences, so that they are the same everywhere:

| When | The page says |
| --- | --- |
| gates B and C are not passed, on every picture | "Not tested yet: these paths have not been held against past days." |
| always, under the spot | "Even a perfect tool's edges are crossed at some moment on about 1 day in 7. One crossing is not a fault." |
| the group of India VIX has not passed | "Not to be trusted yet: on past days that began this calm, the real price left these edges more often than it should." (or "this nervous") |
| the group has few days | "Few days: this rests on 93 past days." |
| spreads | "Fast-market spreads rest on 1 fast fall and 4 fast rises." (the cell's own count) |
| a Budget day | "Budget day: these paths are too calm. On N earlier Budget days the index moved x times as far as drawn. Look at them." (N and x counted when the answer is made) |
| an RBI or election day | "The RBI decides today: history understates such days." |
| a monthly expiry day, until T49 has passed | "Monthly expiry: its last half hour moves further than a weekly one's, and these paths do not know that yet." |
| a large opening gap | "Large gap this morning: N such days in the history." (N counted when the answer is made, large as in T21's table; nothing more is said) |
| events not entered | "Nobody has entered the events of 2021, so this day may be one." |
| a bent line | "Hardly any drawn path gets there. This one is pushed." |
| a price beyond the traded strikes | "Beyond the last strike that traded at the start." |
| a halted path | "Trading halts here (10% before 14:30, or 15%). Nothing is drawn after it." |
| a named day | "One real day, not a likelihood." |
| minutes left out | "12 minutes left out at this speed." |
| an expiry day from 14:30 | "The last hour of an expiry day was judged by no mark: nothing vouches for these prices." |
| the last half hour of an expiry day, where the at-the-money IV and the smile stood | "Not shown: in the last half hour part of the settlement is known, and a volatility read from what is left is far too high." |
| what time takes | "₹31 goes by 14:00 if the index is then where it is now, after its usual ups and downs; 62 points either way make it good. Whoever sold it keeps it only then." |
| after a fast move, for a contract | "Its highest price since the fall began: ₹93 at 10:30, with the index at 24,700. To be worth that again now, the index must be at 24,654." |
| the same, for a contract that was at the money at its peak | "This comes back only if the index does." |
| to a buyer | "For ₹93 the index must fall another 196 points from here." |
| to a seller | "₹78 has gone since the peak. It is undone if the index falls 196 points again, and after a fast move that can happen within minutes." |
| under both | "Before the spread: a buyer gets the bid, a seller pays the ask, and after a shock they stand further apart." |
| where the premium went | "₹53 because the index came back, ₹17 because time passed, ₹8 because volatility cooled." |
| the peak is out of reach of the rule | "More than 3% away, further than the rule was measured." |
| the check after fast moves has not passed | "What it takes to see the peak again is not shown: after fast falls the real premiums did not follow the rule." |
| days that turn | "Of the 2,000 paths 214 fall hard and come back, 187 rise hard and fall back. From this hour 1 in 9 past days did one of the two." |
| under it, always | "Which of them comes is not foretold: these paths are picked by what they do later." |
| the premiums after a turn have not passed | "What a put and a call are worth after the turn is not shown: on past days volatility cooled in more ways than on the paths." |
| a part of the day whose proof is not trusted | "What time takes in the afternoon is not shown: on past days it did not fit the real premiums." |
| theta beside the replay's | "For the next hour, counted by how much the market usually moves in it. The replay counts by the wall clock." |

A warning stands beside the number it is about, with its count, never in a corner of its own.

## What is used again, and what must change

Read for this plan, under `ui/src/`:

| File | Used how |
| --- | --- |
| `replay/charts/paneChart.ts` (`createPaneChart`) | as it is for the real price; gains two methods: attach a drawing, and put the pointer at a minute (`setCrosshairPosition`). It has 349 lines, so nothing else goes in |
| `replay/charts/pnlArea.ts` | the pattern for the cloud: a series primitive on the canvas with theme and scale |
| `replay/charts/SourcePicker.tsx`, `source.ts` | the choice of a chart's content; the strategy's groups, futures and other securities are not offered here |
| `replay/charts/daySeries.ts`, `useDaySeries.ts` | the real line of a chart |
| `replay/charts/Legend.tsx`, `PaneTools.tsx`, `priceFloor.ts`, `dayFrame.ts` | the reading, the bars' width, the least span, the day's slots |
| `replay/useReplaySession.ts`, `useReplayStream.ts`, `Transport.tsx`, `Timeline.tsx` | the clock; the what-if is a replay |
| `chain/ChainTable.tsx` | the chain; it gains one optional column, the price at the start |
| `components/SectionIndex.tsx` | how the app watches what is in view |

**Not used:** `ChartPane.tsx` and `ChartGrid.tsx`. They are built around a strategy's fills, boxes and levels and around a fixed layout of at most four (`layouts.ts`, `MOST_PANES`). The page has its own pane, `whatif/WhatIfChart.tsx`, from the same small parts, and its own list. The replay's four-chart layouts stay as they are.

**Only charts in view are drawn and asked for.** A chart further than one screen away **[p]** keeps its place and height, with its name, and holds no canvas and no numbers; the page asks for `picture?of=` with the ones in view and one screen around. So thirty charts cost what four do.

**Remembered in the browser** (`strategyspace.whatif`): the list of charts, each with its look; a strike as **its distance from the at-the-money strike at the start** ("4 strikes below"), since a price level of another day would be meaningless; the switches. Not the question: that is the address, `/what-if?underlying=NIFTY&date=2021-02-01&minute=09:45&seed=…&rule=1`, so a link opens the same picture.

**The per-second day** moves the real price within the minute; the cloud and the lines stand until the next minute's picture ([the two kinds of data](market.md#the-two-kinds-of-data)). The address carries `source=seconds` for it.

## States

- **Before a start:** the question alone, with one sentence on what the page does, and the last start as a button.
- **Reading:** the page keeps its shape; the first picture replaces it whole. Later pictures replace each other without a flicker, the old one standing until the new one is there.
- **No picture at a minute** (no smile, no index): the real chart goes on, the cloud is absent, and the reason stands in its place: "No option around the index traded at 13:07, so nothing is drawn."
- **No rule installed:** "No rule is installed, so nothing can be drawn." The page offers no start.
- **Refused day:** before 2020 "no rule made only from earlier days exists"; a locked day, "kept unseen until the tool has been tested on it"; a day of another expiry kind the tool does not price.
- **A failed read:** the last picture stays, marked with its minute, and the app's `ReadFailure` with "Try again".
- **Waiting:** "Two others are being drawn. Yours comes next."
- **Closed elsewhere:** as the replay says it, since opening Replay or Simulator closes this one.
- **The day's end:** the last picture's lines against the real day, and where the real price stood against the edges at 15 minutes, 60 minutes and the close.

## The tasks

### T26: a chart with a cloud

`ui/src/whatif/charts/cloud.ts` (the primitive: cloud, edges, middle, lines, outline, trace, names at the right end), `WhatIfChart.tsx`, the two methods of `paneChart.ts`. Colours from the checked palette in both themes; the lines differ by dash as well as by colour, and carry their names. Tests: what is drawn for a given picture, against a recorded list of canvas calls; a picture of another version never mixes with the one shown; nothing is drawn left of the picture's minute but outline and trace. Control: draw the grid upside down.

### T27: the page, its question and its clock

`pages/whatif/WhatIfPage.tsx`, the route, the menu entry in the group Explore, search, crumbs, `api/queries/whatif.ts`, the link from a replay, of candles or by the second. Tests: the address round trip, with its source; a day held one way offers no choice; the place among the paths follows the second and no picture is asked for in between; days `offer` refuses cannot be chosen and say why; the seed drawn once stays in the address; a link of an older rule says so.

### T28: the long page of charts

`ChartList.tsx`, `remembered.ts`, `pointer.ts` (one store, so a move of the pointer renders no page). Add, move, remove, with the keyboard too. Tests: twelve charts, of which only those in view ask and draw; the pointer on one sets all; a remembered list with an unknown entry keeps the rest; a strike remembered as a distance lands on the right strike of another day. Control: ask for every chart.

### T29: the added line, the table of the lines and the switches

The four kinds, their words, the bend and the warning; the outline and the trace; the whole real day. Tests: one added line at most; a named day after the start is not offered; the real-day switch sends no request to the what-if.

### T30: the chain, and why a price moved

`ChainPart.tsx`, `WhyMoved.tsx`, `PricedIn.tsx`, `SmileChart.tsx`, `MoveTable.tsx`. They follow the pointer, asked for at most once every 334 ms and only while in view. Tests: the forces of a line add up to its price as shown, with gamma inside the index's part and never beside it; the real day's add up with "not explained", which no line carries; a press on a price adds its chart once; an unknown price shows its reason, not 0.

### T31: trust, warnings and states

Every sentence of [Words](#words) from the answers' fields, none made up by the page; every state above. Both themes at 1280 wide; at 375 wide the charts one below the other, the question folded. Tests: each warning appears with its count and goes with its reason; a group that has not passed marks the cloud itself, not only the text; before gates B and C have passed every picture, the spot's and each chart's, carries "Not tested yet"; the side to which the rule leaned is the installed report's, and without one the page says that none is there; no percentage is found on the page. Control: take "Not tested yet" from the page's own address in place of the answer.

### T42: what time takes, and the Greeks

Before a part of time is shown, its proof is run once more with the rule that stands after gate A ([measure.md](measure.md#t40-what-time-alone-takes)).

`TimeTakes.tsx`, `GreeksTable.tsx`, the dashed line in the contract's chart. Tests: worth now and time value add up to the price; the horizons of a day with 1 day left hold today's close and tomorrow's 09:20, those of an expiry day do not; a horizon past the expiry is not offered; a part that is not trusted says so and shows no number; the move that makes good stands beside every figure of time, and its absence has a reason; the word "income" is on no page.

### T46: the peak

`PeakPart.tsx`, the two thin lines in `WhatIfChart.tsx`. Tests: no fast move, no part and no line; the three parts add up as shown; the level moves with the minute and the peak does not; the buyer's and the seller's sentence stand together, and "before the spread" under them; a contract that was at the money at its peak carries its one line more, another one does not; a side whose check has not passed shows its reason and no number; no percentage of T45 before its check has passed.

### T55: the pivot levels as marks

(UI-33, the operator, 26 December 2026.) On the spot's chart, as thin named lines that can be switched off, all from the session before alone: its high, low and close; the pivot P = (high + low + close) ÷ 3; **the central range,** from (high + low) ÷ 2 to 2P less that, a narrow band around P whose two ends count as levels; and on either side three lines made from P: R1 = 2P − low, S1 = 2P − high, R2 and S2 = P ± (high − low), R3 = high + 2(P − low), S3 = low − 2(high − P). At each, once the paths have passed gate B, how many of the 2,000 reach it by the close: "R1: 764 of 2,000 paths reach it." **They are marks and no force:** no path knows a level, and the page says so once, and that the count is by the minutes' closes. **The session before is the trading day before this one.** Where it is not held no level is shown, and the page says why: "No levels: the day before this one is not held."

Tests: the lines and both ends of the central range by hand from one session, a close above the middle of the day and one below it; a day whose session before is not held shows none and says why, and no older session stands in for it; every path is the same to the byte with the levels shown or hidden; the count is the answer's, by every minute as it is drawn and not by the close alone; a level that the index has passed already says so and carries no count; the switch asks nothing of the server; before gate B no count is found. Control: make the lines from today's own prices.

### T58: days that turn, on the page

`TurnsPart.tsx`, from the answers of T24, asked by the same definition from the start the user has chosen. The contracts with a chart are priced on every path already, the two at the money are added. Tests: the counts are the answer's; the two at-the-money contracts stand there with no chart open; the three moments and the minute of the turn stand together; fewer than 100 paths show the count alone; before B11 has passed no premium is found in the block, and its reason stands there; the sentence that nothing is foretold is always there; the figures of past days are the answer's, counted anew, never written into the page.

### T32: the manual, the documents, the journeys

`docs/manual/what-if.md`, and its entry in the Docs page: what the cloud is, what the lines are, how to judge it, what it cannot say, in plain words. [dashboard](../../dashboard.md) §3 (the menu; who sees what: every user, their own) and a section for the page; the documents of T24 if anything moved.

Journeys (`ui/tests/e2e/whatIf.spec.ts`, `whatIfCharts.spec.ts`), on a made-up day and a made-up table of 300 past days that a committed test helper writes: open, read the three lines, play ten minutes and see the picture's minute follow; add four charts, reload and find them; put the pointer on one and read the same minute on all; add a target; press a price in the chain; a day before 2020 refused; Replay opened in another tab closes this one with its words. The crawl, the menu's and the documents' journeys know the page.

Acceptance: the whole suite green; at 60 times speed with four charts the page stays at or above 30 frames a second on the development laptop **[p]**, measured as `replayStill.spec.ts` measures stillness.

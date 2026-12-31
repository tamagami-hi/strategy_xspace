# E34, stage 3: the What if page

T26 to T32, T42, T46, T55, T58 and T65 of [the plan](README.md). **[p]** marks a number the plan proposed and the operator approved with it.

**The operator, 26 December 2026:** charts first, the spot on top; below it as many as wanted, on one long page that scrolls; on each the premium of a call or put, the at-the-money straddle or an IV, as chosen; the option chain too; the cloud, both extremes and the normal line set apart, and the real day beside them.

**Decided anew on 27 December 2026** (UI-34), in place of the one long page: "i want to split the screen at 70:30 where in the 70 percent the size remain and unscrollable but can be divided into 4 parts like how the replay page's charts shows up, then on the rest 30 it will be scrollable and with a plus symbol to add more chart if the user desires." With it come a button that swaps a small chart with a big one, tabs in the right column, and a line between the two sides that can be dragged. The rest of the wish of 26 December stands: as many charts as wanted, each with what is chosen for it.

## Written before the gates, released after them

(ENG-46, the operator, 26 December 2026.) The page and its routes may be written before gates B and C, to be looked at. Until both are passed:

- they live **on a branch and on the test stack only;** nothing of them is on `main` or in a release;
- **How far the paths are tested is said once,** in plain sight in the line above the charts: "Tried on open days, not yet on unseen ones", with the whole sentence as its title, until the installed rule says that the paths have passed (the operator, 29 December 2026, ENG-55). No chart and no tab says it again; a test that failed is still said wherever it matters.
- no percentage, no count at a level and no premium after a turn is shown, as below;
- no gate, no mark and no test falls away. If a gate fails, the page waits or changes with what comes back.

## Where it stands

A page of its own, **What if** (UI-32: two words, no hyphen, wherever the app shows it), at `/what-if`, in the side menu's group with Replay and Simulator, directly below Build (UI-29). The group itself comes earlier, with E36; this work adds the third entry, its icon, its place in the search and the breadcrumbs. The home page and the replay do not change, but a replay, of a candle day or of a per-second day, gains one link: "What if, from this minute".

## The frame, and what stands where

(UI-34.) At 1280 by 720 and larger the page itself does not scroll; only the right column does.

| Where | Its share | What stands there |
| --- | --- | --- |
| The first line | the whole width, always there | [the data](#the-data): historical or live, by the second or by the minute |
| The row on top | the whole width, always there | the question, the clock, the layout buttons; below them the line of [where it stands](#the-row-on-top) |
| The left side | 70 of 100 at first (UI-34, UI-43) | 1, 2 or 4 big charts. It never scrolls and keeps its size while the column does |
| The right column | 30 of 100 at first, as high as the left side, at least 21 rem | nine tabs: Charts, Lines, Chain, Why, Time, Turns, Basis, Table, Dictionary. Turns, Basis and Dictionary carry their whole names, "Days that turn", "What it rests on" and "What the words mean", as the heading inside. Where the row is too narrow for them they go on in a second one. The column is a panel like any other of the project and scrolls by itself |

- **All charts are one list in one order.** The first 1, 2 or 4 of it, as the layout says, are the big ones; the rest are the small ones in the tab Charts. Another layout moves the border and no chart.
- **The two sides are equally high on every tab** (UI-42), and 70 to 30 wide (UI-43, the operator, 31 December 2026: "i already said this as as decision that the split would be 70:30"). Two equal halves stood on main for one hour on 31 December 2026 and were a misreading. In the tab Charts the small charts stand one under the other at every width of the column, each a square as wide as the column (E34:103, the operator, 31 December 2026).
- **The line between the two sides** can be dragged, by the pointer or with the arrow keys, and its place is remembered; a double press brings 70 to 30 back. The column keeps at least its 21 rem, and the big charts enough to be read.
- **One minute for the whole page:** the figures over every chart, big and small, and the tabs read the minute under the mouse. **The crosshair is drawn only on the chart the mouse is over,** and on none while it is over no chart (UI-44, as UI-10 on the replay page; the operator, 31 December 2026).
- **Nothing that comes and goes changes the size of a big chart,** as on the replay page: the line above the charts keeps its height, and only the notice of an announcement takes a line of its own, for its 15 minutes or until it is closed.
- **No chart holds a notice** (UI-40, the operator, 30 December 2026: "i don't need a notification inside the chart"). A chart has its name, its line of values, its switches and the names of its lines. What is special about the day stands as its short name, "Budget day" or "Few days", in the line above the charts beside the word on the test; the whole sentence is the name of that button, and a press opens the tab Basis at its block. What is to be known of one chart stands in Basis under that chart's name. Only a chart that cannot be drawn, or that has no path at this minute, says why in its place.
- **The ground of the page's own colour, without a grid, is the drawing's alone.** All else, the charts' heads, the column, its tabs and tables, wears the panels' colour of the project's themes.
- **On a narrow screen,** below the 48 rem at which the side menu becomes a drawer, the two sides stand one below the other, the big charts first and then the tabs. The line between them is gone and the page scrolls as a whole; the row on top stays.

### The data

(PRJ-29 to PRJ-31, the operator, 27 December 2026.) **The first line of the page is the switch "Historical data | Live data".** Under historical data stands "By the second | By the minute": the archive or the candles. The list of days holds every day of both; one that the chosen data lacks cannot be chosen and says so, "held by the minute alone".

**Live data** takes the place of the question: the index, since when it is live, the last price with its age and whether it came from the line or from the recorder's file, and how many minutes are missing, up to three of them named. There is no clock to move, no start and no new seed: the picture follows the market, drawn anew once a minute by the server and asked for once for each version. "Live" stands on every picture, and the warning above the charts as on any day. A replay with a strategy or with trades is closed only after a press; a page that is loaded anew goes on with the same picture, and its paths stay ranked from the minute they were. The other pages never show a live day.

**The switch neither opens nor closes the line to the exchange.** It can be pressed from the opening to the close of a session alone, also while the server still waits for its line, because the recorder's file has the prices. At any other time, and while live data is off, it is shut, looks shut and says why: "Live data opens at 09:15." It opens and shuts by itself, by the server's clock and without a reload. An address that asks for live data outside a session opens on historical data and goes live with the opening. While prices come from the recorder's file because the app's own line is not set up, the line says that in one sentence; an admin also reads how many settings are missing, and their names behind "Which?", which opens below the line. The server's `warnings` are counted beside them as notes and open with them, for everybody. A live what-if that the server has lost, as after a restart of the app, is opened again by itself with the next status that is read; the page then says once that added lines and kept pictures of before are gone.

**The end of the day** (PRJ-31). When the session has ended the switch goes back to historical data by itself and is shut for today. The last picture stays, also after a reload and until a newer live day has one, with "Snapshot of 2026-12-28" on it; nothing new can be drawn or kept on it. The line says "This is a snapshot of 2026-12-28.", and once the archive holds the day "The replay of this day is ready.", how many of its minutes differ from the archive, and a button that opens it by the second at the minute the live picture began. A start of another day takes its place; it is then offered again below the question.

### The row on top

**The question.** Underlying, day (only days `offer` allows; an expiry day marked as everywhere, [dashboard](../../dashboard.md) §2, rule 13), minute, **Start**. Then the replay's clock: play, pause, step a minute, the speeds as the replay's own row of buttons (UI-41), and the day's bar, which takes a line of its own before it gets too short to use.

**The line below it,** where it stands: the clock's time, the spot and India VIX; the minute the picture stands on, and how many minutes were left out; **"Keep this picture"** with "Paths ranked since 09:45" ([T65](#t65-the-ten-closest-paths-on-the-page-the-market-as-candles)); on a per-second day also where the price stands among the paths at this second, counted from the lowest: "near the 80th path of 2,000". A place, not a chance. Where the page is narrower than 100 rem the line always holds two rows, so that no chart changes its size when a word comes or goes.

**The layout buttons** are the replay's: one chart, two side by side, two one above the other, four. The replay's one large and two small is not offered.

### The left side

It opens with two charts, **the spot above and the at-the-money straddle below;** the at-the-money IV follows as the first small one. Where the layout has more places than the list has charts, the empty place offers "Add a chart".

**The spot.** The market as candles alone up to the picture's minute, with no line through their closes (the operator, 29 December 2026: "only keep the candles for the real market"). On a running day the candle of the minute still going on stands after it, on the charts of the index, India VIX, a straddle, a call and a put, and follows the newest price about once a second; when the minute has ended the server's own candle takes its place, and without a price heard in the minute there is none (E34:107, UI-47, the operator, 31 December 2026: "the paths should get drawn as per min just the value for the spots should be updated in the chart as well"). The charts of IV go by the minute. From the picture's minute the cloud, pale, darker where more paths run; the two edges and the middle; the three lines and the added one; [the ten closest paths](#t65-the-ten-closest-paths-on-the-page-the-market-as-candles) of a picture that was kept, from the picture's minute to the close; and, once switched on, the first cloud of the day as a thin outline from the picture's minute on and the edges as drawn 60 minutes ago as a trace over the minutes that came since. The ground is plain, without a grid, and as dark as the right column's. Nothing is written inside a chart: the reading, its live word and its warnings stand in one row above it, the paths' values show over it only while the pointer is on it, and the names and prices of the levels stand in the tab Lines. A button beside the layouts fills the screen with the page. **Every chart has Fit,** pressed from the start (UI-41, the operator, 30 December 2026): the whole day from left to right with every price that is drawn, again with every new picture. The day ends at the price scale, with no empty place after its close (E34:103). A drag, a zoom or a pull on the price scale turns it off for that chart alone, and a press turns it on. A chart that is opened, given another content or taken across the border between the two sides is fitted again. The spot is moved like any other chart and cannot be removed, nor turned into another, so it is always on the page, once.

**Every other chart,** big or small, has the same parts as the spot, for its contract: the same paths, in the same colours. What it shows is chosen in the chart itself.

**What has which look,** in every chart (UI-35), told apart by more than colour:

| What | Colour | Drawn |
| --- | --- | --- |
| the market up to now | neutral | candles, the running minute's among them, hollow when the price rose and filled when it fell, never green or red; all filled below 2 dots a candle, where nothing hollow can be seen |
| the whole real day, when switched on | the same | its candles go on past the picture's minute to the close |
| Upper extreme | green, the palette's gain | solid |
| Lower extreme | red, the palette's loss | solid |
| Normal | white, on the light theme the darkest neutral | solid |
| the added line | a colour of the palette | dashed |
| the ten closest | ten colours of their own, none near the green, the red or the market's blue | the thinnest, solid; while one is pointed at it is wide and the others pale. On an expiry day they end at 15:00 in the chart of the at-the-money straddle: from there it jumps with every change of its strike, on real days as on the paths, and ten such lines cannot be read. The cloud and the named lines go on, and the readout knows them to the close |
| all other paths | the pale cloud | never as single lines |
| the two edges, and where half of the paths stand | the neutral | hairlines: the edges solid, the half dashed; at the pointer also where 90 of 100 stand |

### The right column

**Charts.** The small charts, one below the other, as many as wanted. **Each is as high as the column is wide,** also when the line between the two sides is moved. **A plus, "Add a chart" by name and tooltip alone, stands in the middle below the last one** and adds to the end of the list; there is no limit. Each can be moved up or down among the small ones, and removed. **The swap button takes a chart across the border with one press:** it changes places with a big one, each with its look. That is the big chart last pointed at, else the lowest one, and the button names it: "Swap with the at-the-money straddle". When a big chart is removed the list closes up, and the first small one becomes big.

India VIX may be added like any other: the real one only. **No path is drawn on the chart of a volatility,** neither there nor on an IV (the operator, 29 December 2026), and the chart says why: the options' prices on the paths hold it already.

**Lines.** What each line is, in words: "Lower extreme: the path nearest the lower edge", and under the three (UI-39): "Each line is one past day, brought to today's size, so two days can show the same line." A choice to add **one** more line: an ordinary day, a target ("reaches 25,127 by 12:00", given as a level or as points above or below the present price), a move by the close, or a named extreme day. **Draw again** takes a new seed. Then the table of the lines, on its side so that it fits the column: a column for each line and for the real day, a row for each figure: close, change, lowest, highest, largest hour, and the start's at-the-money straddle at its highest, its lowest and at the close. Below it **"Closest to the market since 09:45"**: how many of the 2,000 paths stayed within so many points of the index on average, and the table of the closest ten of them: rank, colour, average gap, largest gap, the gap now with its sign, and where the path closes. Then the switches, which hold for all charts, big and small: cloud, outline, trace, the ten closest, [the pivot levels](#t55-the-pivot-levels-as-marks), and **the whole real day.** The outline, the trace and the real day are off at every visit. This last one reaches the drawing only: the page reads the real day from the replay's `series`, never through the what-if.

**Chain.** While the day runs it opens on **Real**, which is the market now (E34:104, the operator, 31 December 2026: "live and real are the same thing"; a choice named Live beside it is gone): the market's own prices of the strikes that are followed, nearest expiry, 50 on each side, moving every second, each change in the colour of its way for that second. The tab names the strikes it follows, says when the prices stopped, and gives an option that has not been heard of for more than 5 seconds the time it was; what has no price of today says so. It needs no picture. While the pointer is on an earlier minute of a chart, from 09:20 on, Real shows the prices of that minute, each with its price at the picture's minute; when the pointer leaves, the market now is back. Otherwise, or on a line chosen, the option chain at the pointer's minute, on that line (lower, normal, upper, added, or the real day up to now): each price with its price at the start. A press on a price adds its chart to the end of the list. **The spread is a choice in the tab:** left out at first, as measured, 3 times or 10 times as wide. The price stays the middle one, the same as in its chart; below it stand what a buyer pays, the price and half the spread, what a seller gets, the price less half of it, and on how many past days that spread rests. A spread that no day measured is unknown, with its reason. **While the column is narrow the chain shows fewer columns:** the call's price, the strike and the put's price, each price with its price at the start in small type below it. With more room the prices at the start and the IVs get columns of their own. The column's own width decides, not the window's.

**Why.** Four parts, one below the other:

- **Why the price moved,** for the contract chosen, in rupees and as bars, by [the forces](market.md#the-forces-in-rupees): the index, with gamma named inside it; the time; volatility; the smile; the futures gap. On a line they add up to the price to the paisa and nothing is left over. On the real day one bar more stands beside them, **"not explained"**: the real price less the rule's. After 15:00 of an expiry day the real day's time and volatility are one bar.
- **Priced in against what came,** for each line and the real day: "this path moved 1.4 times what the options priced". No average of that number over the paths is offered. At the start it also says what the options expect beside what the paths make, by one measure: "From 09:20 the options price an average move of 0.64% to the close. The paths make 0.60%.", with a warning when the two lie further apart than on 95 of 100 past days: then the options know of something history does not.
- **The smile** at the start and at the pointer's minute, one over the other. Inside the last half hour of an expiry day it is not shown ([measure.md](measure.md#the-pass-marks)).
- **The table** of index moves against volatility moves, every cell priced.

**Time.** For the contract chosen, as in the tab Table: a strike and what stands there, a straddle, a call or a put (E34:105). The first strike of the list is "At the money", with the strike it is held at beside it; below it stands every listed strike. **Why** has the same choice, and the two tabs share it. Three parts:

- **What time alone takes** ([measure.md](measure.md#what-time-alone-takes)): its price split into worth now and time value; what goes in the next 15 and 60 minutes, by 15:00 and by the expiry, and with 1 day left by today's close and by tomorrow's 09:20; in rupees, for a lot and as a share of the time value. Always beside it the other side: the move, up and down, that makes it good. In the contract's chart a thin dashed line, "if nothing moves"; along each line of the picture, time's part so far. All of it for one contract or the at-the-money straddle, never for a whole strategy: that is the second stage.
- **The Greeks** (T41), a small table for the picture's minute and for each line at the pointer's minute.
- **The peak,** after a fast move ([market.md](market.md#t43-the-peak-and-what-it-takes-now)): the contract's highest price since the move began, with its minute and the index then; the index level it takes to see that price again, new at every minute; and where the premium went since, in three parts that add up. For the buyer and for the seller, the bad case as plainly as the good one. Below that, for each minute of the answer, what the contract is worth with the index back where it stood at the peak, and what time has taken by then. In the contract's chart a thin line at the peak, in the spot's a thin line for the level it takes, which moves away as time passes. The day's highest price stands beside it in small type.

**Days that turn,** the tab Turns ([market.md](market.md#days-that-turn)): how many of the 2,000 paths fall hard and come back, and how many rise hard and fall back; beside each, how many past days did the same from this hour. For the at-the-money put and call of the start and for each contract with a chart, on those paths alone: the price now, at the path's own low or high, and at 15:15 or the settlement, the middle one and where 90 of 100 lie. The low comes at another minute on each path, so the block says when, the middle and 90 of 100. Fewer than 100 such paths: the count alone. No premium after a turn stands there until B11 has passed.

**What it rests on,** the tab Basis. What is known of the day's events, how many past days stand behind the paths with the warning when they are few, before 09:30 that India VIX is the evening's and before 09:45 that how lively today is rests on few minutes, what is to be known of each chart of the page, under its name, the tests that have an outcome, the operator's own notes on this rule and form ([`notes`](answers.md#the-offer): what a test on private prices has found is said by them and never by the page's own words), the tool's own record once there is one, the trading halts and on how many fast days the spreads rest. The rule's numbers, the days of each stretch of a path and what is not built yet are not on the page.

**What the words mean,** the tab Dictionary beside Basis (the operator, 30 December 2026). Every word the page uses, once, under the name of the first tab that uses it, each with one meaning everywhere. "Settlement" says there that the paths take it from the minutes and the exchange from every trade, so an option that ends right at its strike can be paid a few rupees more or less than a path says.

### What is said of chances

**No percentages** stand on the cloud, the edges or a line until marks B and C have passed; afterwards what may be shown comes back to the operator as a question.

**Two questions go to the operator with the page's design:** which percentages, if any, may be shown once B and C have passed; and whether the Greeks' step in volatility (T41, T42) is one point of the yearly figure or a usual change until the chosen minute, beside a usual move of the index in the same time.

## Words

The page's sentences, so that they are the same everywhere:

| When | The page says |
| --- | --- |
| gates B and C are not passed | "Tried on open days, not yet on unseen ones", once, in the line above the charts; once one has failed, "The paths have not passed their test" or "The options' prices have not passed their test" in its place |
| a note is laid beside the rule | its words, in the tab Basis, under the name of each chart it is about or, where there is none, with what it is about, on days with as many days left |
| the straddle lay outside its band on 7 or more of the last 20 counted days, on a day with 0 or 1 day left (UI-45) | "Careful: the straddle left its band on 8 of the last 20 days", in the line above the charts, so beside the prices of every tab; a press opens Basis, where the whole of it stands first: "Careful: on 8 of the last 20 days with 0 or 1 day left, the straddle stood outside its band an hour later. The bands may be too narrow or too high just now." |
| in Basis, the straddle's band | "The straddle's band: 6 of 20 days counted so far.", then "The straddle stood inside its band an hour later on 17 of the last 20 days with 0 or 1 day left." Only days before the one on the screen count |
| always, under the spot | "Even a perfect tool's edges are crossed at some moment on about 1 day in 7. One crossing is not a fault." |
| the group of India VIX has not passed | "Not to be trusted yet: on past days that began this calm, the real price left these edges more often than it should." (or "this nervous") |
| the group has few days | "Few days: this rests on 93 past days." |
| spreads | "Fast-market spreads rest on 1 fast fall and 4 fast rises." (the cell's own count) |
| a Budget day | "Budget day: these paths are too calm. On N earlier Budget days the index moved x times as far as drawn. Look at them." (N and x counted when the answer is made) |
| an RBI or election day | "The RBI decides today: history understates such days." |
| a monthly expiry day, until T49 has passed | "Monthly expiry: its last half hour moves further than a weekly one's. The paths draw it so, and that has not passed its test yet." |
| a large opening gap | "Large gap this morning: N such days in the history." (N counted when the answer is made, large as in T21's table; nothing more is said) |
| in the line below the row on top, beside "Keep this picture" | "Paths ranked since 09:45" (the same minute) |
| on a picture that is gone when it is to be kept | "The picture of 10:05 is gone, because a newer one has been drawn. Press again to keep that one." |
| the ten closest, over their table and beside their switch | "Closest to the market since 09:46" (the minute of the kept picture) |
| under the heading | "37 of 2,000 paths stayed within 14 points of NIFTY on average." |
| under it, always | "Close so far says nothing certain about the rest of the day." |
| fewer than 15 minutes since the kept picture | "Too early to say. The paths are ranked from 10:01." |
| under the table of the closest paths | "Each line goes on from the present price, by the past days its path is made of." |
| no path is close | "None of the 2,000 paths has stayed close to the market (within 14 points on average)." |
| events not entered | "Nobody has entered the events of 2021, so this day may be one." |
| a bent line | "Hardly any drawn path gets there. This one is pushed." |
| in Basis, under the name of the at-the-money straddle | "Each path changes to the strike at its own money, so this shows the decay, not what one straddle once bought or sold is worth. A dot under the real day marks a minute in which its own strike changed." The strike of a bar stands beside its price. On an expiry day also "After 15:00 on an expiry day this straddle jumps each time its strike changes, on real days as on the paths. So the closest paths end there in its chart." |
| beside the choice of the at-the-money straddle in Time and Why | "held at 25,000" |
| in Basis, a start before 09:30 | "India VIX closed at 13.72 the evening before. It counts until 09:30, because the first minutes of a day move it too much. 151 past days had as much time left and one near it. From them the paths take how the options' volatility moves by itself." From 09:30 on "At 09:30 India VIX stood at 13.72." in its place |
| in Basis, the days the index is drawn from | "The index on the paths is drawn from 1,500 past days, some more often than others, so together they say as much as 880 drawn equally often." It names the run with the fewest, and its own days, which are more than those with as much time left |
| in Basis, a picture before 09:45 | "How lively today is rests on few minutes so far. Until 09:45 one quiet minute narrows the cloud more than it does later in the day, and one lively minute widens it more." |
| in Basis, of a chart with a price beyond the traded strikes | "Beyond the last strike that traded at the start." |
| the chain with the spread left out | "Without the spread: whoever buys pays more, whoever sells gets less." |
| the chain with it, 3 times as wide | "In small type below each price: what a buyer pays, what a seller gets, on how many past days that spread rests, and the price at the start." and "The spread is 3 times the one measured on those days." |
| half of the spread is as much as the price | "gets nothing", and below the table "A seller gets nothing where half of the spread is as much as the price." |
| a halted path | "Trading halts here (10% before 14:30, or 15%). Nothing is drawn after it." |
| a named day | "One real day, not a likelihood." |
| minutes left out | "12 minutes left out at this speed." |
| an expiry day from 14:30 | "The last hour of an expiry day was judged by no mark: nothing vouches for these prices." |
| the last half hour of an expiry day, where the smile stood | "Not shown: in the last half hour part of the settlement is known, and a volatility read from what is left is far too high." |
| what time takes | "₹31 goes by 14:00 if the index is then where it is now, after its usual ups and downs; 62 points either way make it good. Whoever sold it keeps it only then." |
| after a fast move, for a contract | "Its highest price since the fall began: ₹93 at 10:30, with the index at 24,700. To be worth that again now, the index must be at 24,654." |
| the same, for a contract that was at the money at its peak | "This comes back only if the index does." |
| to a buyer | "For ₹93 the index must fall another 196 points from here." |
| to a seller | "₹78 has gone since the peak. It is undone if the index falls 196 points again, and after a fast move that can happen within minutes." |
| under both | "Before the spread: a buyer gets the bid, a seller pays the ask, and after a shock they stand further apart." |
| where the premium went | "₹53 because the index came back, ₹17 because time passed, ₹8 because volatility cooled." |
| with the index back at the peak's level, for each minute of the answer | "If the index is back at 24,700 at 13:00, this option is worth ₹71.50. Time took ₹15.00 of its peak and calmer prices took ₹6.50." or "Time took ₹38.50 of its peak; livelier prices gave back ₹7.50." |
| an edge that is open for a part of the way | "The upper edge is not known all the way: one path at least has no price there." The rest is drawn. |
| the peak is out of reach of the rule | "More than 3% away, further than the rule was measured." |
| the check after fast moves has not passed | "What it takes to see the peak again is not shown: after fast falls the real premiums did not follow the rule." |
| days that turn | "Of the 2,000 paths 214 fall hard and come back, 187 rise hard and fall back. From this hour 1 in 9 past days did one of the two." |
| under it, always | "Which of them comes is not foretold: these paths are picked by what they do later." |
| the premiums after a turn have not passed | "What a put and a call are worth after the turn is not shown: on past days volatility cooled in more ways than on the paths." |
| a part of the day whose proof is not trusted | "What time takes in the afternoon is not shown: on past days it did not fit the real premiums." |
| theta beside the replay's | "For the next hour, counted by how much the market usually moves in it. The replay counts by the wall clock." |

A warning of a tab stands beside the number it is about, with its count, never in a corner of its own.

## What is used again, and what must change

Read for this plan, under `ui/src/`:

| File | Used how |
| --- | --- |
| `replay/charts/paneChart.ts` (`createPaneChart`) | for the market's price; the look of its candles is handed in, neutral here and unseen below 2 dots a candle, while the replay's keep the gain and loss colours; gains one method: attach a drawing |
| `charts/palette.css`, `charts/chartTheme.ts` | the palette; it gains ten colours for the ten closest, in both themes |
| `replay/charts/pnlArea.ts` | the pattern for the cloud: a series primitive on the canvas with theme and scale |
| `replay/charts/SourcePicker.tsx`, `source.ts` | the choice of a chart's content; the strategy's groups, futures and other securities are not offered here |
| `replay/charts/daySeries.ts`, `useDaySeries.ts` | the real line of a chart |
| `replay/charts/layouts.ts`, the layout buttons of `replay/Strip.tsx` | the left side's one, two or four places. What this page remembers it keeps under its own name, never under the replay's |
| `components/Tabs.tsx` | the right column's tabs |
| `replay/charts/Legend.tsx`, `PaneTools.tsx`, `priceFloor.ts`, `dayFrame.ts` | the reading, the bars' width, the least span, the day's slots |
| `replay/useReplaySession.ts`, `useReplayStream.ts`, `Transport.tsx`, `Timeline.tsx` | the clock; the what-if is a replay |
| `components/SectionIndex.tsx` | how the app watches what is in view; here it is the column's view, not the window's |

**Not used:** `chain/ChainTable.tsx`, of whose columns only the price and the IV exist here: the chain has a table of its own, `whatif/chain/PriceTable.tsx`. Nor `ChartPane.tsx` and `ChartGrid.tsx` themselves. The page takes the replay's layouts of up to four and nothing of a strategy's: both files are built around its fills, boxes and levels. The page has its own pane, `whatif/WhatIfChart.tsx`, from the same small parts, for big and small charts alike, and its own list. The replay page stays as it is.

**What is drawn and asked for:** the big charts always; of the small ones those in the column's view and one screen of the column around it **[p]**, and only while the tab Charts is open. Any other small chart keeps its place and height, with its name, and holds no canvas and no numbers. The page asks for `picture?of=` with these. An answer holds at most 8, so with more the page asks twice, the big charts in the first request. **Never two versions in one view:** if the two answers are not of the same version, the picture before them stands until both are. So thirty small charts cost what the few in view do. A tab that is not open asks for nothing.

**Remembered in the browser** (`strategyspace.whatif`): the layout; the place of the line between the two sides; the one list of charts in its order, each with its look; a strike as **its distance from the at-the-money strike at the start** ("4 strikes below"), since a price level of another day would be meaningless; the switches. Not the question: that is the address, `/what-if?underlying=NIFTY&date=2021-02-01&minute=09:45&seed=…&rule=1`, so a link opens the same picture.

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

`ui/src/whatif/charts/cloud.ts` (the primitive: cloud, edges, middle, lines, outline, trace, and no word), `WhatIfChart.tsx`, the two methods of `paneChart.ts`. Colours from the checked palette in both themes, each line with [its own look](#the-left-side); the lines differ by dash as well as by colour, and carry their names. The market's neutral candles and the ten closest come with T65. Tests: what is drawn for a given picture, against a recorded list of canvas calls; a picture of another version never mixes with the one shown; nothing is drawn left of the picture's minute but the market, outline and trace, and with T65 the ten closest. Control: draw the grid upside down.

### T27: the page, its question and its clock

`pages/whatif/WhatIfPage.tsx` with [the frame](#the-frame-and-what-stands-where): the row on top, the left side with its layouts, the line between the two sides, the right column with its tabs; the route, the menu entry in the group Explore, search, crumbs, `api/queries/whatif.ts`, the link from a replay, of candles or by the second. Tests: the page opens with the spot above the at-the-money straddle; from two places to four and back no chart changes its place in the list, and an empty place offers a chart; the line moved by the pointer and by the keys, held at the column's 21 rem and at the other end, and there again after a reload with the layout; what the replay page remembers is untouched; a tab that is not open asks for nothing; the address round trip, with its source; a day that the chosen data lacks says so and cannot be chosen; the place among the paths follows the second and no picture is asked for in between; days `offer` refuses cannot be chosen and say why; the seed drawn once stays in the address; a link of an older rule says so. Control: let every tab ask.

### T28: the long page of charts

(Named before UI-34, and the task keeps its name. The charts are now one list over both sides.) `ChartList.tsx`, `remembered.ts`, `pointer.ts` (one store, so a move of the pointer renders no page). Add, move, remove, and swap with a big one, with the keyboard too. Tests: twelve charts, of which only the big ones and those in the column's view ask and draw, and the big ones alone while another tab is open; one press swaps two charts, each with its look, and the button names the big one last pointed at, else the lowest; a big chart removed, and the first small one is big; the spot is moved and swapped and never removed; the list in its order again after a reload; more than 8 charts come in two requests, the big ones in the first, and two answers of different versions are never shown together; the pointer on one, big or small, sets all; a remembered list with an unknown entry keeps the rest; a strike remembered as a distance lands on the right strike of another day. Control: ask for every chart.

### T29: the added line, the table of the lines and the switches

The tab Lines: the four kinds of an added line, their words, the bend and the warning; the table on its side; the switches for all charts: the cloud, the outline, the trace, the pivot levels and the whole real day (the ten closest, their table and their switch come with T65). Tests: the table is whole at the column's 20 rem; a switch reaches big and small charts alike; one added line at most; a named day after the start is not offered; the real-day switch sends no request to the what-if.

### T30: the chain, and why a price moved

`ChainPart.tsx`, `WhyMoved.tsx`, `PricedIn.tsx`, `SmileChart.tsx`: the tabs Chain and Why. (`MoveTable.tsx`, the table for moves of both, went when the tab Table came with volatility across it.) They follow the pointer, asked for at most once every 334 ms and only while their tab is open and they are in the column's view. Tests: the chain shows its fewest columns at 20 rem and all of them in a wider column, by the column's own width; the forces of a line add up to its price as shown, with gamma inside the index's part and never beside it; the real day's add up with "not explained", which no line carries; a press on a price adds its chart once, at the end of the list; an unknown price shows its reason, not 0.

### T31: trust, warnings and states

Every sentence of [Words](#words) from the answers' fields, none made up by the page; every state above, and the tab What it rests on. Both themes at 1280 by 720; at 375 wide the two sides one below the other, the big charts one below the other too, the question folded. Tests: a warning that comes or goes leaves every big chart its size; each warning appears with its count and goes with its reason; a group that has not passed marks the cloud itself, not only the text; before gates B and C have passed every picture, the spot's and each chart's, carries "Not tested yet"; the side to which the rule leaned is the installed report's, and without one the page says that none is there; no percentage is found on the page. Control: take "Not tested yet" from the page's own address in place of the answer.

### T42: what time takes, and the Greeks

Before a part of time is shown, its proof is run once more with the rule that stands after gate A ([measure.md](measure.md#t40-what-time-alone-takes)).

`TimeTakes.tsx`, `GreeksTable.tsx`, both in the tab Time; the dashed line in the contract's chart, big or small. Tests: worth now and time value add up to the price; the horizons of a day with 1 day left hold today's close and tomorrow's 09:20, those of an expiry day do not; a horizon past the expiry is not offered; a part that is not trusted says so and shows no number; the move that makes good stands beside every figure of time, and its absence has a reason; the word "income" is on no page.

### T46: the peak

`PeakPart.tsx`, in the tab Time below the Greeks; the two thin lines in `WhatIfChart.tsx`, wherever the contract's chart and the spot's stand. Tests: no fast move, no part and no line; the three parts add up as shown; the level moves with the minute and the peak does not; the buyer's and the seller's sentence stand together, and "before the spread" under them; a contract that was at the money at its peak carries its one line more, another one does not; a side whose check has not passed shows its reason and no number; no percentage of T45 before its check has passed.

### T55: the pivot levels as marks

(UI-33, the operator, 26 December 2026.) On the spot's chart, wherever it stands, as thin named lines, all from the session before alone: its high, low and close; the pivot P = (high + low + close) ÷ 3; **the central range,** from (high + low) ÷ 2 to 2P less that, a narrow band around P whose two ends count as levels; and on either side three lines made from P: R1 = 2P − low, S1 = 2P − high, R2 and S2 = P ± (high − low), R3 = high + 2(P − low), S3 = low − 2(high − P). At each, once the paths have passed gate B, how many of the 2,000 reach it by the close: "R1: 764 of 2,000 paths reach it." **They are marks and no force:** no path knows a level, and the page says so once, and that the count is by the minutes' closes. **The session before is the trading day before this one.** Where it is not held no level is shown, and the page says why: "No levels: the day before this one is not held." Their switch stands with the others in the tab Lines.

Tests: the lines and both ends of the central range by hand from one session, a close above the middle of the day and one below it; a day whose session before is not held shows none and says why, and no older session stands in for it; every path is the same to the byte with the levels shown or hidden; the count is the answer's, by every minute as it is drawn and not by the close alone; a level that the index has passed already says so and carries no count; the switch asks nothing of the server; before gate B no count is found. Control: make the lines from today's own prices.

### T58: days that turn, on the page

`TurnsPart.tsx`, the tab Days that turn, from the answers of T24, asked by the same definition from the start the user has chosen. The contracts with a chart are priced on every path already, the two at the money are added. Tests: the counts are the answer's; the two at-the-money contracts stand there with no chart open; the three moments and the minute of the turn stand together; fewer than 100 paths show the count alone; before B11 has passed no premium is found in the block, and its reason stands there; the sentence that nothing is foretold is always there; the figures of past days are the answer's, counted anew, never written into the page.

### T53: what if one share, or the banks, move, on the page

`ShareMoves.tsx`, in the tab Lines below the added line, only where the offer has `shares`. A choice of the five heaviest shares and "The banks", each with its weight; a field for the percent with a step of 0.1, held to the largest move that was tested, which stands beside it; one button, "Show it", and "Take it off". The answer stands below in words and on the spot's chart as lines of a look of their own: the middle one, and 90 of 100 on either side, over the next hour alone. The question is kept while the replay is on the page, so the lines stay when another tab is opened. The block then stands on what was asked. As soon as something else is chosen to move, the answer goes off, block and lines: a refusal of one never stands above the answer of another. Where a share's prices end before the day, the block says on which day and how many trading days are missing since.

> If HDFCBANK falls 1% by 11:15, NIFTY stands between 19,940 and 20,010 in 90 of 100 paths, with 19,975 in the middle. Without it, between 19,952 and 20,057. Its own weight alone moves NIFTY by 0.13%.
>
> This tells what came along in past hours in which HDFCBANK fell like this. It does not foretell that HDFCBANK will fall. It rests on 1,874 of 2,000 paths.

A new picture asks again by itself and the answer goes on from its minute; until it is there the old lines are taken off, not left beside a new cloud. After 14:15, and where the test has not passed, the reason stands in place of the button. Option prices are not told, and the block says so: "What options would cost then has not been tested, so it is not shown."

Tests: the words from the answer's fields, for a fall, a rise and the banks; the largest move holds the field; one press asks once and a new version asks again; the lines of an older version are never drawn; without `shares` in the offer the block is not there; each refusal in plain words.

### T65: the ten closest paths on the page, the market as candles

(UI-35, the operator, 27 December 2026: "Rank them with colors and scores with 1-100", the market "as candles with a line on it connecting the closing of every minute"; later the same day only the paths closest to the market so far are listed, by their gap in points.) The ranking is the engine's; the page takes it from the answer and works out none of it.

- **A picture that is kept.** The cloud is drawn anew at every minute, and on a new picture no path has yet been tried against the market. So one picture is kept and held against every minute since. At first it is the picture of the start; **"Keep this picture"** takes the present one in its place, and the count begins anew. The button stands in the line below the row on top. It sends the picture's version and reads the picture again, so the closest paths, their gaps and their minute always come in one answer; a refusal says its reason. Going back before the kept minute gives the choice up, and the next picture drawn is kept. The page always says since when. The cloud, the edges and the three lines go on being those of the newest picture.
- **The ten closest** are ranked from the kept minute on and drawn on every chart from the picture's minute to the close, never over the past, also not when a line is pointed at. Each line begins at the present price and goes on by the past days its path is made of; the table says so in one sentence. **A path keeps its colour as long as it is among the ten,** whatever its rank; one that comes in takes the colour of the one that left. So no line changes its colour from one minute to the next.
- **Close** is a path whose average gap to the index since the kept minute is at most a quarter of the average half-width of the band over the same minutes, every minute counted the same. At most ten of the close ones are listed, by average gap, and none where no path is close. Before 15 minutes have passed nothing is ranked, only [the words](#words).
- **Never "likely".** The words are "closest so far" until the test of T64 has passed. Whether it has comes with the answer, and without that word from the answer the page has no other sentence.
- **The market** has the look that stands in the table of [the left side](#the-left-side), on every chart: neutral candles and nothing beside them. The line through their closes, asked for with UI-35, went on 29 December 2026.
- **The table** and the switch stand in the tab Lines; the switch is on at first. A row that is pointed at lifts its path on every chart.

Files: `ui/src/whatif/charts/closest.ts` (the ten lines and their ranks), `whatif/lines/ClosestPaths.tsx`, `pages/whatif/KeepPicture.tsx` and `useKeeping.ts`, the look handed to `paneChart.ts`, the ten colours in `charts/palette.css`.

Tests: ranks, gaps and order are the answer's, unchanged; before 15 minutes no line, no colour and no number, and the words with the minute from which the paths are ranked; the words for no close path; no "%" and none of the words likely, likelihood, chance or probability in anything of this part; a path that stays among the ten keeps its colour while its rank moves, and a newcomer takes the free one; a kept picture changed clears all ten until its own 15 minutes have passed; the whole real day switched on or off changes no rank, and asks nothing; the ten and the newest picture are never mixed up, each with its own version; every chart draws the same ten; the ten colours pass the palette's test for contrast and for colour-vision deficiency in both themes, against each other and against the green, the red and the market's blue, and every line is told apart without its colour; a rising and a falling candle differ by their body and by no colour, and the replay page's candles stay as they are. Controls: give the colour by the rank; draw the candles in green and red.

### The tab Table

`whatif/table/`: `TablePart.tsx` with its cards, `TableCard.tsx`, the four fields in `TableFacts.tsx`, `TableChoices.tsx`, `WorthGrid.tsx` and `CellSplit.tsx`; what is asked in `cards.ts`, what is said in `tableWords.ts`. The figures come from the route of [answers.md](answers.md) and the page works out none of them, but for the change from now, the rupees of a lot, and what the option would pay at a level, which it takes from a cell to name the time value.

On a running day the table asks with `live=true` once a second while it is in view, every ten seconds once the prices have stopped for a minute (E34:106). A field that nobody typed in follows the market; while the hand is in it, it stands still. A typed one stands in the accent's colour and one press lets all follow again. The cards, what is typed and the pressed cell stay while the page is left and come back to. A new strike or option clears what was typed. The nine levels go down the side, the highest on top, and the times or volatilities across; the end is the settlement. The width of the column decides how many of those across are seen, from 41 rem on all, and never how many are asked for; rupees take one fewer. Nothing scrolls sideways at the least width of the column. The colour says less or more than now in four depths, and the number always stands in the cell. A price from before 09:30 is offered with its name and taken only by a press.

The last line, "needs", and the colour "your price is back" stand only where the answer names a level or says that it failed. While it says `level_not_judged_yet` the table has neither.

Tests: one ask for each table and picture, none out of view; each typed figure by itself; a figure that means nothing is named beside its field and nothing is asked; where the rule was never measured the page asks for a price; the parts of the pressed cell, and what its price is made of; no part of time in the column of now; one ask a second on a running day alone, and the button under the finger stays through it; both kinds of columns and which of them give way first; the words foretell nothing. Controls: show the needed level without its mark; colour a side that has not passed.

### T32: the manual, the documents, the journeys

`docs/manual/what-if.md`, and its entry in the Docs page: what the cloud is, what the lines are, how to judge it, what it cannot say, in plain words. [dashboard](../../dashboard.md) §3 (the menu; who sees what: every user, their own) and a section for the page; the documents of T24 if anything moved.

Journeys (`ui/tests/e2e/whatIf.spec.ts`, `whatIfCharts.spec.ts`), on a made-up day and a made-up table of 300 past days that a committed test helper writes: open, read the three lines, play ten minutes and see the picture's minute follow; at 1280 by 720 the page has nothing to scroll and the column has, and the big charts keep their size while it does; take the layout of four, add charts to the column, drag the line between the two sides, reload and find all of it; swap a small chart with a big one; put the pointer on one and read the same minute on all; open every tab; add a target; play past the fifteenth minute and find the ten closest on the chart and in the table, keep the present picture and read "Too early to say"; press a price in the chain and find its chart in the column; at 375 wide the two sides one below the other; a day before 2020 refused; Replay opened in another tab closes this one with its words. The crawl, the menu's and the documents' journeys know the page.

Acceptance: the whole suite green; at 60 times speed with four big charts the page stays at or above 30 frames a second on the development laptop **[p]**, measured as `replayStill.spec.ts` measures stillness.

# Getting started with StrategySpace

StrategySpace tests trading strategies on Indian index and stock derivatives against what the market actually did, second by second. You describe a strategy once, run it over a range of past days, and read what it would have traded, earned and paid. You can also watch any single day play back with your strategy trading in it.

Used it before? [Release 1.9.0](#what-is-new-in-release-190) adds the years and the splits; [What is new in release 1.8.0](#what-is-new-in-release-180) says which results change and what the new messages mean.

## What it is

- **The data** is an archive of per-second market data saved every trading session: the option chains of indices such as NIFTY and SENSEX with their spot, India VIX, index futures, and the F&O stocks with their futures. Each second holds the prices, the bid and ask, volume and open interest that were captured then. Beside it stand FYERS' minute candles, years longer, which runs, sweeps and replays can read too.
- **Finished days only.** A day can be tested once it is archived after the close. Today's session is never part of a backtest.
- **A backtest** runs a strategy over a range of days and keeps every fill, trade and day, with its metrics and charts. A Python analysis of the result follows each run.
- **A replay** plays one day at the speed you choose, with or without a strategy attached, and draws on its charts what the strategy sees and does at each second.
- **No orders.** StrategySpace backtests, replays and analyses. It holds no broker account and places no orders.

## Signing in

Everyone reaches the app through the company's sign-in page first. Then you sign in to StrategySpace itself with the user id and password the admin gave you. These Docs need no app account: the sign-in page links to them ("Read the docs").

## The pages

The side menu holds every page. At its top, **New** opens a new strategy, run or sweep in one click. The top bar has search (Ctrl K, or ⌘ K on a Mac), whether the market is open, the jobs running and queued, the bell with what was shared with you and, for an admin, what there is to enter or confirm, the theme (light, dark or the system's) and your account menu.

| Group | Page | What it is for |
| --- | --- | --- |
| Dashboard | Home | your latest finished run, what data the archive holds (with a calendar of its days), recent results, jobs and your strategies |
| Build | Strategies | your strategies, each with its versions, runs and hold-out |
| Build | New strategy | the builder, which writes a strategy step by step |
| Explore | Replay | one day played back, with a strategy or without |
| Explore | Simulator | a day traded by hand: options and futures placed at the day's prices, with the book's payoff, Greeks, margin and alerts |
| Explore | What if | 2,000 ways the rest of a day could go from one of its minutes, with the options priced on each |
| Test | New run | sets up a backtest of a strategy's version |
| Test | Runs | every run, its status and headline numbers; tick runs to compare them |
| Test | New sweep | sets up a sweep: one strategy run many times over its parameters |
| Test | Sweeps | every sweep, with its best trial |
| Test | Analyses | the Python analyses of your runs and sweeps |
| Test | Compare | up to six finished runs side by side |
| Activity | Jobs | every run, sweep and analysis job, with its progress; cancel a run or a sweep here |
| Activity | Shared with me | runs other users shared with you, read-only |
| Activity | Share | share a run or give a copy of a strategy to users you pick, and see and stop what you shared |
| Help | Docs | these manuals |
| Account | Change password | your app password |

An admin also sees the **Admin** group: **People** (Users, Usage, Audit), **Market data** (Archive and scans, Lots by day, Store, Holidays, Special sessions, Events), **Costs and rates** (Lot sizes, Splits, bonuses and rights, Charges, Sessions, Brokerage plans, Freeze quantities, Repo rate) and **System** (All jobs, Settings, Service health).

**Splits, bonuses and rights** (an admin's page under Costs and rates) holds each stock's splits, bonuses, rights issues and demergers: the first day at the new price, and how many new shares were given for old ones. A rights issue or a demerger takes a factor instead, the price as traded over the held one, from 1.02: for a rights issue 1 over the adjustment factor in NSE's circular. Two events of one stock on the same day, such as a split together with a bonus, are not supported yet: the second row is refused. The app never proposes one of these two; enter it by hand. The app proposes a row when NSE raises the lot of all of a stock's living contracts. In NSE's files of September to December 2026 that happened twice, for TECHM's 1:1 bonus and BOSCHLTD's 20-for-1 split. The seven stocks whose lots NSE halved on 27 October 2026 kept their price, so a smaller lot is never proposed; enter a consolidation by hand. The lots cannot tell a split from a bonus, and the app does not check the price: read the row's note and the exchange's notice, edit the row if it is wrong, then confirm it as a split or as a bonus. Only a confirmed row changes a run. Before a confirmed split, a strategy that trades or reads the stock's futures or options runs with the share's prices put back as they traded, because FYERS adjusts old share prices for a later split and not the contracts that had expired by then. The contract month the split falls in is left out until that day, by name, and so is a day whose scale no confirmed row explains, which happens most for a factor under about 1.05. If a row's first day is too early, the days that show it are left out too, and the reason names the row to correct. A strategy of the shares alone keeps its days and the prices as held. A position held over the split is left out of every figure. Remove a row that is no split, and it is not proposed again. The setup pages say beforehand what a split does to the range you chose, and the result names the factor used, the days and the positions.

**Special sessions** (an admin's page under Market data) holds the sessions an exchange keeps on one date with hours of their own, such as the Muhurat session: its date, exchange, segment (`fo` or `cm`), open, close, a label and its source. A run over that date trades in those hours, unless it leaves special sessions out. Entering or removing one writes that date's stored market rows again, so the per-minute table reads its hours; a view that leaves special sessions out of a run that met none says so.

## A first strategy

Open **New strategy**. On a wide screen the page has three columns: an index of its sections on the left, the sections in the middle, and on the right the strategy in plain words ("Sell 1 ATM CE and 1 ATM PE on NIFTY at 09:20, …") with the validation's verdict. The sections, in order:

1. **Basics and instrument:** a name, and the underlying, picked from what the archive holds. An underlying or instrument that cannot be backtested is listed but disabled, with the reason.
2. **Timing:** intraday, BTST or positional; the entry, at a time or within a range; the exit time.
3. **Entry:** at the entry time, on momentum, on a range breakout, or on a condition you write as an expression ([expressions.md](expressions.md)).
4. **Legs:** each leg's action, instrument, strike rule and lots, its stop-loss and target, how it protects a profit, and any re-entry. **Show the option chain** shows a past day's chain, where clicking a call's or a put's price adds a leg.
5. **Exits and risk:** exit conditions, and the stop, target and limits on the whole strategy.
6. **Filters:** the days to keep, by DTE, weekday, India VIX, regime or date.
7. **Parameters:** named values a sweep can vary.
8. **Execution:** the slippage percentage, the price strikes are chosen by, and what to do with a leg that cannot be resolved.

Common fields come first, and the rest sit under **More options**. **Validate** checks the whole document and marks each problem at its field. **Save as version 1** keeps the strategy and goes on to set up its run. A saved version never changes: editing a strategy saves a new version, and every run names the version it ran. [strategies.md](strategies.md) describes every field.

## A first run

**New run** (or Set up a run on the strategy's page) has these sections:

- **The data:** first, the data the run reads: **Seconds** (the archive, per second), **Minutes** (FYERS candles) or **Both** (a seconds run and a minutes run side by side), each offered only where the range holds it. Only the chosen type's fields follow. Where the range holds both, Seconds offers to run the days only the candles hold too, and Minutes the days only the archive holds; ticked, the other type's fields join the page under a heading naming those days. The box starts unticked and is never ticked for you: a seconds run reads seconds alone, a minutes run minute candles alone, and the result says above its tabs which days of the range were left out for that, and why. A sweep, a walk-forward and a hold-out's spend follow the same rule.
- **The range:** the days to test. Click a year to take it whole, a second year to stretch over both, a chosen one to go back to it alone, or **All**; or type your own dates, which are used exactly as typed. A new setup starts where the index's weekly expiries begin, 2019-02-15 for NIFTY and 2023-08-07 for SENSEX, or at the first day the chosen data holds where that is later, as Seconds does, and ends at the last day held; the line under the dates says which. Any other index, and every stock, starts on the first day of its option chain in the candles that has a lot size and charges of its own (for shares alone, charges). A test from an earlier day runs too: it uses the nearest lot size and charges entered, and the page lists each one before you press **Start**, with the date it is really from and the dates it stands in for. The result lists the same. A day before the first market hours entered is still refused, and the page says so. The line then also says from when the chain is held, and the start moves back by itself when an admin enters older lot sizes and charges. On Seconds it starts with the days Seconds holds. An underlying with no option chain in the candles, or none with a lot size and charges, starts with the days Seconds holds too, and the line says which. The years go back to the chain's first day, and stay there to click. Until you set the dates yourself, they move with the data you choose. **Start** stays off, with the reason, while the range cannot be backtested. **Special sessions** includes or leaves out the days the admin entered with hours of their own, such as the Muhurat session: included (the default), such a day is traded in its own hours; left out, it is a filtered day named `special_sessions`. A sweep and a hold-out's spend offer the same choice.
- **Per second** (Seconds): each traded instrument's days in the archive, the calendars of those days, the days left out because their strike axis may be wrong with **Include them**, and the fill model and the fill delay (below).
- **On minute candles** (Minutes): the candles' days in the range, the bar timeframe, the candle path, the candle slippage and the IV form, none chosen for you, and the delta, ours (Black-76 on each close) unless you choose FYERS' own, and the IV kept at each entry, ours at the moment of the entry unless you choose FYERS' own of the last closed minute. That last one changes no trade: it is the figure the results hold against how much the market then moved. The page says under the fields what each one changes. The IV form does two things: it is the volatility that `atm_iv` reads, and it decides how often an entry rule is looked at, at all four prices of a bar or once at its close, also for a strategy that never reads `atm_iv`. Take FYERS' own IV with care: on expiry days before 2025 it is far too low, the more so the later in the day. A minutes run asks no fill model: a stop, a target or a trail fills at its level where the price passed it inside the bar, or at the bar's open where that was already past it; a rule to enter or to leave fills where it became true, if that point can be worked out; every other exit fills at the price at which it was seen, and every other entry (a breakout, a momentum entry, a re-entry, one at a set time) and the exit at a set time at the next of the bar's four prices, which after a bar's close is the next bar's open. There is no delay.
- **The run:** its name; the capital, which the ratios are worked out on; and a brokerage plan, or none.
- **The benchmark:** an optional annual Sharpe ratio to measure the result against.
- **The base view:** the strategy's own filters and slippage percentage, shown read-only.

**Start** queues the run. **Jobs** and the job indicator in the top bar show it running. When the admin holds work during market hours, runs and sweeps wait for the close, and the banner says so.

## Reading a result

A run's result opens on **Summary**, one page that answers whether the strategy made money and whether the figures can be believed:

- **The result**, one sentence: the net profit, which costs are in it, the days tested, and whether enough days were tested for this Sharpe ratio.
- **Eight figures**, each with what it means under it: net profit, win rate, average win and loss, profit factor, biggest fall, Sharpe ratio, Calmar ratio, and winning and losing runs. The Sharpe ratio shows its likely range once the full analysis is done.
- **Profit so far, day by day**, with the fills marked and the biggest fall shaded.
- **Profit by month** and **Profit by week**, a bar each; press one to see its trades.
- **Expiry day against the day before**, and the **best and worst trades**.

A run of several years has more points than the chart can show, so it draws each step's first, last, lowest and highest point, a step being a trading day or a part of one, and a line under it says so; zooming in shows nothing finer until you press **Draw all … points**. The figures never use the drawn points. The chart's **Indicators** menu holds the Fibonacci ladder, off until you tick it: its EMAs count the curve's own points (a day each when the view has a slippage percentage or is an adjustment), drawn as on the replay's charts, with no factor field, and a curve of fewer than eight points has no ladder line. The other tabs:

| Tab | Holds |
| --- | --- |
| Trades | every trade in entry order, press one to open its legs, with filters that keep or drop a whole trade; **Days**, a calendar and a row per day, click a day to replay it with the strategy; **Paths and exits**, how trades moved while they were open and what another stop or target would have made; **Events**, every decision the strategy made, in words |
| When it works | one question at a time: days to expiry, weekday, time of entry, how it closed, India VIX and more, by whole trade or by leg, and where the profit came from: time decay, direction, movement and volatility |
| Risk and confidence | how far it fell, the bad days, one likely range for each main figure, what a bad stretch could look like, and whether it is getting weaker |
| Costs and margin | what trading cost, slippage in three figures with its detail behind a button, and the margin used |
| All figures | every figure in one list with a search box, how each is worked out, and what this run had nothing to show for; then any other analysis you ask for |

**A trade is a whole trade** (ANA-33), called a position in the files: a book's round trip from flat to flat, the strategy's legs together, or each side's own with `books: "per_side"`. A straddle whose call stops and re-enters while its put is held is one trade; a put credit spread and the call credit after it, each its own book, are two; an exit and an entry in the same second are two. The run lists read the trades with the legs beside (for example *70 trades, 140 legs*), and the win rate, profit factor, expectancy, largest win and loss, streaks, edge ratio, holding time, cost per trade, P&L per lot and the Monte Carlo drawdowns all count whole trades: each tip says so. A single-leg strategy's figures are what they were. A run kept before whole trades were counted shows them without a rerun; one whose strategy document cannot be read stays counted by leg and its tips say so; a rule added after the run never stops it reading. An analysis kept before that marks its trade numbers *counted by leg*: ask for it again to count whole trades. In a sweep each trial names its unit, and a trade objective ranks trials only against those counted the same way.

**Views and adjustments.** A result is read under a view. The **base view** applies the strategy's own filters and slippage percentage. For an intraday strategy the run trades every day and the filters are applied afterwards, so you can change them without running again: **Adjust** opens the filters (DTE, weekdays, excluded dates, special sessions, regimes, India VIX) and the slippage percentage, and **Apply** records the new settings as an adjustment and switches the page to it. For a BTST or positional strategy only the slippage can be adjusted. The view picker switches between the base view and every adjustment. Each new adjustment counts as one more trial of the strategy, because trying settings is a search ([sweeps.md](sweeps.md#the-trial-ledger-why-every-trial-counts)).

The owner can also **Share** a run, from the run's own **Share** or from the Share page, and **Remove** a share. A strategy is not shared: a copy is given instead, which becomes the other user's own strategy and names you.

## Sharing with other users

Open **Share** in the menu. Under **Share or give**, choose **A run** and the run, or **A strategy**, the strategy and its version (the latest is chosen first). Then tick the users in **Share with**: every active user is listed by name, you are not, and **Find a user** narrows the list as you type part of a name. Tick as many as you like, then press **Share read-only** for a run or **Give a copy** for a strategy. A line for each user says how it went, and names anyone it could not reach, such as an account disabled a moment ago.

- **A shared run** is read whole by each user you share it with, its tabs, adjustments and analyses, and changed by nobody but you. They find it under **Shared with me**.
- **A copy** is a strategy of the receiver's own, version 1 of the version you chose. What they change in it never touches yours.
- **What you shared and gave** lists each run you shared and each copy you gave, with whom and when. **Stop sharing** on a run's row asks first, then closes the run to that user. A copy stays its receiver's.
- The run's own **Share** and the strategy's **Give a copy**, on its Sharing tab, use the same list of users.

**The bell** in the top bar counts what is new for you: a run shared with you, a copy given to you, and a share stopped, each saying who did it and when. Open it to read the list; choosing one marks it read and opens the run or the copied strategy. A notice that a share was stopped opens the run only for its owner; for anyone else it is only marked read. **Mark all read** clears the count. The bell reads again about once a minute, so a share made by someone else shows within a minute.

**For an admin, the bell also says what there is to do,** above the shares and in its count ("Notifications: 2 to do, 1 unread"). Each line opens the page where the thing is done, at the row it names where there is one, and goes by itself once it is done:

| What it says | When | Page |
| --- | --- | --- |
| Confirm the 2-for-1 split or bonus of TECHM, first day 2026-11-30 | a split or bonus, proposed or entered by hand, is not confirmed | Splits, bonuses and rights |
| Confirm the rights issue of LT, first day 2026-12-22 | a rights issue or a demerger entered by hand is not confirmed | Splits, bonuses and rights |
| The lots of TECHM and GMRAIRPORT rose in NSE's file of 2026-11-27, and no row explains it. It may be a rights issue, a split or bonus, or NSE's own revision: look at the exchange's notice | NSE raised the lot of all of a stock's living contracts by no ratio of a split or a bonus, or by one that was not proposed because another row of the stock is within 10 days; one line for each day | Splits, bonuses and rights |
| Enter the exchange holidays of 2027: NSE has 1, against 15 in 2026; BSE has none yet | from 1 December for the next year, and at any time for this year, while an exchange has none, or fewer than two thirds of the year before's | Holidays |
| Enter the repo rate change to 5.5%: RBI moved it between 2026-10-02 and 2026-10-09, and its figures do not give the day | the last import of RBI's figures holds a change without a date, and no row stands for it | Repo rate |
| Look at the charges of NSE and BSE: they usually change on 1 April and 1 October, and no row from 2027-04-01 to 2027-05-16 is entered yet | from 7 days before 1 April and 1 October to 45 days after, for each exchange until a charge of it is entered whose first day lies in those 45 days, or **looked at, nothing changed** is pressed for it on the page; a row of another half-year does not count | Charges |

The reminders of the strip under the top bar stand there too: a repo rate neither entered nor checked against freshly fetched RBI figures for 8 days, a failed lot refresh and a failed rate import. **Mark all read** clears the shares alone.

**The rise of a lot is only a sign.** NSE's own revision of its lots can look the same, and no price is checked. Splits, bonuses and rights lists every such rise under **Lots that rose, not yet explained**: NSE's file, the stock, its lot before and now, and the first day at the new price. Where a file before it is missing, that day can be earlier: the list gives the days it lies between, and the form leaves the date for you to enter from the exchange's notice. **Enter a row** starts the form with the stock and the first day; choose the kind there, and for a rights issue give its factor. **Not a split, rights issue or demerger** puts the rise away for good, with your name in the audit log; a row can still be entered by hand. The line leaves the bell when every rise of its day is explained or put away. A row explains one rise, the nearest within 10 days, and only while it is in the table: remove it and the rise is told again. Just after a restart, and on a server without the archive, no rise is known until the app has looked through NSE's files; the page says so.

**The admin** sees a third part of the Share page, **Every share and copy** between all users, narrowed by **Shared by or with** to one user, and may stop any run's share after a question that names both users; the owner and the user it was shared with are both told by their bells. The admin never shares or copies another user's work.

## Watching a day: the replay

Open **Replay**, or click a day under **Days** on a run's Trades tab. Pick the underlying, the day and, if you like, a strategy and its version with its fill model, fill delay and brokerage plan, then press **Watch the day**.

A day of FYERS minute candles takes a strategy too. It follows the strategy exactly as that day's minutes-only run would, so it shows the run's fills and figures. In place of the fill model you choose the candle settings run setup asks for: the bar timeframe, the candle path, the candle slippage in paise and the IV form. None is chosen for you. The delta is ours unless you choose FYERS' own. A day opened from a minutes-only run takes that run's settings. A day opened from a run that mixed seconds and minutes opens from the data that day ran on: a minutes day with the run's candle settings, a seconds day with its fill model. A stock's strategy follows a minutes day as an index's does. A strategy with a DTE filter on an equity, which has no expiry, says in Events at the day's start that the filter is not applied, as its run does. The strip, the panel and the Strategy lines menu each say the day is minute data.

- **The charts:** one to four, in several layouts, each showing the spot, India VIX, the ATM straddle, a straddle, a call or a put at any strike of the nearest expiry, an IV, a future or any instrument the strategy trades, as candles or a line from 1 second to 15 minutes. Indicators (EMA 9 and 21, VWAP, Bollinger 20, 2, RSI 14 and the Fibonacci ladder) step forward with the clock. The **Fibonacci ladder**, off until ticked, draws the EMAs of 8, 13, 21, 34, 55 and 89 of the chart's own bars, so a 5m chart counts five-minute bars, and a line on the longest of them known; the EMAs are dotted and graded in one blue, the 8-bar faintest against the page and the 89-bar strongest (darkest in the light theme, lightest in the dark), and the line is solid, in its own colour, the one the menu's swatch shows. The line has no price label on the axis, so the axis keeps its width. The line is drawn at the factor in the menu's **Ladder line ×** field, ×1.00 until you enter another, and the chart keeps it. The simulator's Charts tab offers the same menu, and a run's equity curve offers the ladder too (on its Overview). **Fit** frames the whole day, **Latest** goes to the current second, and **Measure** draws the change between two points.
- **The strategy drawn:** each position is a box on its instrument's chart, with its entry, stop and target stepping as the engine moves them. The chart **Strategy MTM** shows the strategy's MTM with its overall stop and target. The **Strategy** menu on each chart turns the boxes and the levels on and off. The lines of each entry and exit condition, and a `first_known` ladder's rungs, are in each chart's **Indicators** menu under Strategy lines, each off until you tick it, and the chart keeps what you tick.
- **The transport** under the charts plays, pauses, steps one second, moves back or on by one or five minutes, and plays at 1x to 60x. Space plays or pauses, and the arrow keys step.
- **The panel** at the side shows the net so far, every position, and the events of the day in words, the newest first.
- A chart never shows a second the replay has not reached. A replay keeps playing while you visit another page, and the day's end says what the strategy traded.

## Comparing runs

Tick up to six finished runs on **Runs** and press **Compare**, or add them on the Compare page. It shows their headline metrics side by side, their equity curves overlaid and the correlation of their daily P&L. With exactly two of your own runs, **Compare their Sharpe ratios** tests the difference between them.

## Searching with a sweep

Declare parameters in the strategy's Parameters section, saved as a version. **New sweep** then runs that version once for each combination of the parameters' values (a grid) or for a random sample of them, and ranks the trials by an objective you choose. Ticking **Walk-forward** chooses the best trial on each window of past days and tests it on the next days. The result has five tabs: Summary, Walk-forward (for a walk-forward), Is it real, Heatmap and Analysis. Every trial opens as a run. [sweeps.md](sweeps.md) says how to read the figures that tell a real edge from a lucky one, and how to keep one untouched test with a hold-out.

## How the numbers are made

- **No look-ahead.** A strategy deciding at a second sees only what was captured at or before it, and a bar only after its last second has passed.
- **Fills.** An order decided at one second fills at a later touch: a buy at the ask, a sell at the bid. The fill delay, in whole seconds, is 1 by default; 0 fills at the decision second's own touch and is labelled optimistic. The `ltp` model fills at the last traded price instead, ignoring the spread.
- **Slippage** is reported two ways. The measured slippage of each fill is its spread plus what its delay cost, against the price the strategy saw. The strategy's slippage percentage of the premium is applied after the run, and you can change it on the result.
- **Charges** are worked out for each fill from the admin's tables for the underlying's exchange and the day: STT, exchange transaction charges, the SEBI fee, stamp duty, IPFT, clearing and GST. Brokerage comes from the plan you choose for the run, one order per fill, or one per slice when the order is above the freeze quantity in force for its contract (read each day from NSE's contract file, or entered by the admin); with no freeze quantity in force for an F&O contract the charges read "at least" and the net P&L "at most". An equity leg is always one order, since the cash market has no freeze quantity (SIM-30). With no plan, the net P&L is labelled "excl. brokerage". A charge row the admin has not verified is labelled unverified on the result.
- **Margin** is the exchange margin the positions would have blocked, worked out after the run from the exchange's latest published parameters, with no broker add-ons. The Costs and margin tab shows it beside the capital you entered. It changes no decision.
- **Unknown stays unknown.** A second the archive did not capture is a gap, never filled in. A number that cannot be worked out reads unknown, never 0, and says why: a brokerage plan with no row in force on some days, for example, leaves brokerage, GST and the net unknown on those days, and the tile names the plan and the dates.
- **No invented values.** Lot sizes, charges and the repo rate come from the admin's tables. A run that needs a missing value is refused, naming it. The earliest index days, 2026-07-23 to 2026-08-31, were recorded in an older format whose strike axis may be wrong: runs leave them out unless you include them, and the replay does not open them.

## What is new in release 1.9.0

**A result already stored does not change.** A new run changes only for a stock whose split or bonus the admin has confirmed.

- **Choose the dates by year.** Run setup, sweep setup and the hold-out's form show the years the data holds. Click one to take it whole, a second to stretch over both, or type your own dates, which are used exactly. A new NIFTY setup starts on 2019-02-15 and a SENSEX one on 2023-08-07, where their weekly expiries begin, or where the chosen data begins if that is later. Every other index, and each stock, starts on the first day its option chain is held in the candles.
- **A stock's split or bonus no longer spoils its test.** Before one, a stock's shares, futures and options stand on two price scales, and a run could book the split as a profit or a loss. Once the admin has confirmed it on **Splits, bonuses and rights**:

| Your stock strategy | What a run does |
| --- | --- |
| trades or reads its futures or options | leaves out every day before the split, by name: "before its split or bonus" |
| trades the shares alone | keeps its days |
| holds a position over the split | leaves that position out of every figure, whole, and names it: "left out: held across a split or bonus" |

- **You are told before the run.** The setup says which days a split of the chosen stock leaves out, and names one that is proposed but not confirmed: "is proposed and not confirmed, so nothing is left out for it yet".
- **Make these runs again** once their rows are confirmed: futures or options of TECHM with days before 30 November 2026, and of BOSCHLTD with days before 23 December 2026.

## What is new in release 1.8.0

This release mostly puts right strategies that did less than they were told, or said nothing when they could not trade. **A result already stored does not change.** Where the table below names your strategy, make the run again.

### Whose results change

| Your strategy | Before | Now |
| --- | --- | --- |
| holds overnight (BTST or positional), and one of its exits, or its expiry, found no price that day | every later day's P&L was unknown, and the overall stop and target no longer worked | that hold is left out of every figure, whole, and named; the holds after it are known, and their stops work |
| trades a stock's shares or futures, with a stop, target or trail on the underlying | it never fired | it fires, on the stock's own share price |
| trades a stock's shares or futures on minute candles, and enters on a condition | it entered a little late, or not at all | it enters where the condition became true |
| trades a stock's futures alone on minute candles, and its rules read `spot` | they never held | they work |
| holds a stock's future to its expiry on minute candles, and trades no shares or options | the result was unknown | it settles at the stock's own price at the close |
| trades a stock's options | strikes chosen by delta opened nothing, and IV and Greeks were unknown; an entry on a breakout of the stock's price never came | they work |
| runs a stock on seconds and minutes together | some days were left out though the other source held them | those days run |
| trades an index's futures alone, per second, with a stop, target or trail on the underlying, or reads `pcr(…)` or `iv_rank(…)` | the level never fired; the two values were never known | they work |
| sells or buys an index option at the day's last moment and holds it overnight, with a stop, target or trail on the underlying | it was never judged | it is, from the next session on |
| is tested by a walk-forward on an index's 3- to 60-minute candles | its windows covered only the few days stored at that length, or it was refused | they cover every day a run covers |

An intraday strategy of index options gives the result it gave before, but for that walk-forward.

### What is refused now

Each of these used to be accepted. In the first the rule then never held, and in the second no day was ever kept, so the run looked as if the market had never matched.

- **A stock strategy with no option leg that reads an option's price,** such as `straddle("atm")`: "it reads an option chain (…), which a stock strategy (M&M) with no option leg does not open". Add an option leg, or write the rule on the stock's own price.
- **A stock strategy with a regime filter.** The regimes are worked out for indices only. Take the filter off; VIX, DTE, weekday and date filters stay.
- **A hold-out over dates already spent.** Once a hold-out is spent its dates cannot be locked again, whatever became of its run, nor by a copy of the strategy; among your own strategies, dates a copy spent are spent for its original and its other copies too. Choose other dates ([sweeps.md](sweeps.md#the-hold-out)).

### What a result can now say

| Where | The words | What they mean |
| --- | --- | --- |
| Above the tabs | "An exit had no price, so all that was held with it is left out of every figure", then each hold with its entry day, legs and last known mark | The contract had no price on the day it had to be closed, so the result of that hold cannot be known. **It may have been a loss:** the last known mark is what it was last worth |
| Beside a total, in every list, Compare, sweeps and the home | "2 positions left out: an exit had no price" | The total is that of the other positions |
| Above the tabs | "3 days from … to … are not in this run: only the minute candles hold these days; this run reads the archive's seconds alone" | A run reads only the data you chose. To run those days too, tick the box the line names, in run setup |
| Under a long equity curve | "This curve is long, so … points are drawn" | The highs and lows are all there, and the figures use every point. **Draw all … points** draws the rest |
| Events | "The underlying's own price unknown" | A rule needed the stock's or the index's price and the day does not hold it, so the rule was not judged; the event says why |
| Events | "Option chain not read" | An index's futures strategy reads an option's price, and that day's option chain is missing or not trusted, so nothing entered on it |
| Events | "Overall risk suspended: a leg or an earlier exit has no price" | The overall stop and target wait, because the total is not known. After an exit with no price they wait until that hold ends |
| Events | "Entry missed" | Among its reasons now: an earlier exit was still waiting for a price at the close |

### Also new

- **Run setup** counts the days a run would really walk, and says under the box which data it reads. Choosing Seconds or Minutes unticks the box, since it is another choice on each side.
- **The replay's Strategy MTM chart** fills green while in profit and red while in loss as the P&L moves, and its change is in rupees, since a percentage of a P&L near zero says nothing.
- **Claude** can read a past day's bars from the minute candles too ([claude.md](claude.md)).

### Take care with two stocks

A bonus or a split changes a stock's price and its lot, and a run of release 1.8.0 or earlier did not know of it. **TECHM before 30 November 2026 and BOSCHLTD before 23 December 2026** can have given a wrong result with no warning, for futures and options, and for any position held across those days. Release 1.9.0 leaves them out once the admin has confirmed the two. Across an older split a stock's futures and options are refused, because no lot is held for contracts that expire before 29 September 2026.

## Where to read more

- [strategies.md](strategies.md): every field of a strategy, what happens at each second, the run settings and the validation codes.
- [expressions.md](expressions.md): the expression language for conditions, with worked examples.
- [sweeps.md](sweeps.md): parameters, sweeps, walk-forwards, the hold-out, and how to tell a real edge from a lucky one.
- [simulator.md](simulator.md): the option simulator, a day traded by hand.

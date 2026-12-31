# E34, stage 2: the market itself, 2,000 paths made again at every minute

T14 to T25, T34, T41, T43 and T45 of [the plan](README.md). It starts only when [the volatility rule](measure.md#the-pass-marks) has passed gate A. **[p]** marks a number the plan proposed and the operator approved with it.

**What it does.** Given what is known at one minute of a past day, it makes [2,000](#how-many-paths) ways the rest of the day could go, the index minute by minute and the volatility with it; finds the edges and the three lines; and prices any contract along all of them, and the whole chain along the lines. At the next minute it does it all again, with the same dice.

**Only the time that is left counts.** The paths run from the minute to the day's close and no further: from 09:45 the 345 minutes to 15:30, from 15:00 the last 30. Each path is made of the same clock minutes of past days, so from 15:00 it is made of last half hours alone, and its edges are those of a half hour, not of a whole day.

## Where it lives

Pure code in `crates/ssp-core/src/whatif/`, beside stage 1's; the live part in `ssp-app/src/replay/whatif/`. No migration and no new job.

| File | Holds |
| --- | --- |
| `whatif/past.rs`, `past_table.rs`, `past_file.rs`, `past_days.rs` | the table of past minutes: a day's rows, the table in memory, its file, the reading of the days it lacks |
| `whatif/known.rs`, `played.rs`, `alike.rs` | what is known at a minute, and nothing else; the two kinds of day it reads; the past days that are like it |
| `whatif/dice.rs` | which past day each path takes each run from |
| `whatif/walk.rs`, `size.rs` | a day as its moves a minute; the size expected of what is still to come |
| `whatif/along.rs`, `behind.rs` | the rule along a path; what stands behind a day: the past days like it, as they are lent to a run |
| `whatif/paths.rs` | the 2,000 paths |
| `whatif/cloud.rs`, `lines.rs`, `added.rs` | the edges and the counts; the three lines; a target, a move or a named day |
| `whatif/price.rs`, `halt.rs` | prices along paths, settlement, spreads; the halt |
| `whatif/ranges.rs` | marks B and C |

## The method

**1. The past.** For every past minute of the underlying: the index's close, India VIX, and at each 5-minute mark the smile as it stood (its height, tilt and bend) and the forward's gap to the index. A path on day D may use only days **before D**. While gate B is open the free days alone serve; afterwards every held day before D.

**2. Runs.** The day is cut at fixed clock times into runs of 60, 90 or 120 minutes, counted from 09:15, so the cuts do not depend on where the play began. All three lengths cut at 15:15 and none between 15:00 and 15:15, and that stays so: on days that settle by a mean, what follows the minute 15:00 belongs to it, and only a run copied whole keeps the two together. In each run a path follows one past day, minute by minute, at the same clock times.

**3. Which day.** Days of the same group of time left only (expiry days from expiry days, since volatility's own part comes along). A day's weight is exp(−½·(ln(V now ÷ V then) ÷ 0.2)²) **[p]**, V being India VIX at the same clock minute. Wild days keep the small weight this gives them; no share is set aside for them, which would be our own invention and would bend every chance. A run is taken only if the past day holds its minutes and marks.

**4. Scaled, jumps too, by the size the rest of the day is expected to have.** Each past one-minute move is multiplied by the size expected now ÷ the size expected at that past minute. A form that remembers asks for the size of its next run at every cut; one that does not asks once, for the size of the whole rest of the day, and its formula is made over that stretch: the next hour remembers the last one better than the rest of the day does. The size expected is a formula on what is known at the minute, made from the days before: India VIX, how far the index has moved today so far, yesterday, and the week. **A day's movement counts from 09:16,** today's and every past day's: the first price of a day is a single price, and the step away from it is not a move of the market. In a first look over 1,401 free days India VIX alone explained 59 of 100 parts of how the rest of the day differs in size, with the day so far and the last days 66; after a lively first half hour the rest of the day is about 12% larger than India VIX says, after a quiet one 10% smaller. When India VIX is twice as high, ordinary 5-minute moves are about twice as large and the rarest about three times, so jumps are scaled as well.

**5. Volatility.** At a run's start the path has a smile. Inside the run the measured rule moves it by the index's move and the minutes since the run began (between the measured times the drift and both dials, the one for time and the one of the answer, are a straight line), and volatility's own part **of the same past minutes** is put on top: the height by a ratio, the tilt by a difference. The own part is worked out here, from the run's start, or the play's inside a run: what the past day's smile did, less what the rule says for that day's own move and minutes ([T10](measure.md#the-definitions)). So one past day alone gives that day back. The run's end is the next run's start; the rule is therefore never asked for more than 120 minutes. From 15:00 of an expiry day volatility cannot be read, so there the own part stays what it was. **A mark that is missing stays missing:** a run that would cross it is not drawn from that day; it is counted, never bridged.

**What a past day is read with.** The rule, the clock's weights and the size formula's numbers are the day's own, above and below the line alike, so a past day gives itself back whole. Where the size is asked for again at a run's start, India VIX on the path has moved as it did on the past days it followed, a ratio, before 09:30 from the evening's.

**The smile further out.** A path carries its height and how much of it is not the index's answer, a factor. The start's own smile stands under it: at a place x the volatility is the height, and the factor times what the smile at x stood above its height at the start, grown with the time gone as [the usual smile](measure.md#the-definitions) grows. So the start gives the chain's own prices, and the index's answer lifts all strikes alike, as the rule was measured.

**The paths end when the index stops,** by the sessions in force: 15:30, and 15:15 from 3 August to 4 December 2026. In those months the closing auction is not drawn; it stays in a price as time left.

**6. The same dice.** Path *i* in run *k* has its own stream of numbers, from the seed, *i* and *k* alone. It tries past days in that stream's order and takes the first whose weight beats the number beside it. At the next minute the stream is the same and the weights hardly moved, so nearly every path keeps its past day: the cloud moves because the market moved.

**What is still open, fixed here and chosen on the free days only,** by the least average miss of the index at 60 minutes and at the close (CRPS):

- the run length: 60 or 120 minutes;
- what holds a path's day together, since a quiet day stays quiet and a wild one wild: nothing; **one day's size kept** (each path takes the size of one past day for all its runs); **a volatility model** along the path (after each move the size expected next goes up or down, more after a fall; the kind banks use with this method, GJR-GARCH on top of the hours' pattern, as [Engle and Sokalska](https://ideas.repec.org/a/oup/jfinec/v10yi1p54-83.html) do within a day); or both.

**Two more were added by the operator** (ENG-36): [a path that remembers](#a-path-that-remembers), in two forms. Ten variants, no more. On 29 December 2026 [four others](#paths-that-differ-in-how-lively-their-day-is) took their place beside the plain one (ENG-52). **A known point they have to mend:** in a first look on 26 December, on the same 1,904 free days the paths were made from, the lower edge at the close was a little too tight. Of 635 days that began with India VIX under 14, 12 to 13 closed below it and 4 above the upper one, where a perfect tool gives 2 to 12 a side; middle days 9 and 12, wild days 11 to 13 and 8 to 9. A cloud too tight below makes selling options look free. Short runs were part of it: with 5-minute runs the worst hour fell below its 5% line on 10 of 100 days, with one hour 5.7, with two 4.8. **And the mixing of days:** paths put together from different days are all of middling size. Real days came out smaller than the paths' 5% line on 12 of 100 days and larger than their 95% line on 7; with one day's size kept 2 and 4; with the volatility model 9 and 6, and the model is the one that eased the lower edge at the close (24 days below in place of 26, where a perfect tool gives 7 to 22).

## The two kinds of data

| | A day of FYERS' minute candles | A day of our own per-second data |
| --- | --- | --- |
| Held | NIFTY's chain from October 2018 | from 1 September 2026, some 80 days, with bid and ask |
| A start | at the end of any minute from 09:20 on, where the option prices of the past days begin | the same |
| What is known there | the closes of the minute's candles | the last trade of the same minute: the index's last value, and each option's last price **if its volume grew within the minute**. The same meaning, so the measured rule holds for both |
| The paths | drawn from the past days' minutes | the same past, **minute data** |
| Drawn again | at every minute | at every minute, not every second |
| Between two drawings | nothing: there is no price in between | each second, where the price stands among the paths: how many of the 2,000 lie below it and which one is nearest, both read from the paths at hand, the levels between two minutes on a straight line |

A day held both ways is played from the kind asked for, never from a mixture, as a replay is now. Bid and ask of a per-second day are shown beside the real price; along the paths the spread still comes from the measured table.

**Tested on the 80 days, once.** Nothing is made from them but the spreads (September and October). They test the volatility rule against real bid and ask at gate A (`rule_quotes`) and the paths after gate B (`paths_since_sep_2026`, T25), each in one opening whose result stands. Looking more often and mending what they show would turn them from a test into lessons.

**The lock stays.** The per-second days up to 24 December 2026 all lie after 1 September 2026, so none of them is offered before that lock has been opened for the paths, once, after gate B (`paths_since_sep_2026`, T25). Until then `offer` names the reason, `locked`. The same holds for the minute candles of those days and of 2024 (`paths_2024`). **The unseen days end on 24 December 2026** (the operator, 27 December 2026, ENG-48 and ENG-50). No lock stands after it: a later day may be started and looked at like any free one, and it adds to the past that later days draw from. For the evening and the week before it, the locked days from 18 December on lend it the index's minutes and India VIX, and no option price (ENG-46); this is NIFTY's only. No measuring and no mark reads it (`never_judged` in the report), since it has been looked at while it ran. Its index minutes stand in the clock of the days after it, never in that of a day before it, so no judged day meets them. Before a rule is made with days after it, this end is moved by the operator's word.

## The picture

- **The edges:** at every minute, the 20th lowest and the 20th highest of 2,000 levels, 1 in 100 on each side of as many as are drawn. **Two bands inside them,** counted in the same way: where 90 of 100 paths stand and where half of them do. A cloud is read by its outermost lines first, and those are the rarest.
- **The three lines** are real paths with their zigzag: the one nearest the lower edge all the way, the one nearest the middle (the median at each minute), the one nearest the upper edge. "Nearest" is the mean over the minutes left of the distance divided by half the width between the edges; a tie goes to the lower number. Not the path that merely closes 20th: on simulated days such a path stood anywhere in the cloud an hour after the start, so its line would jump at every redraw.
- **The cloud:** at every minute how many paths stand in each of 160 **[p]** equal steps between a little outside the lowest and the highest edge; those beyond are counted apart.
- **The at-the-money straddle rolls** (E34:82, the operator, 29 December 2026, asked whether the decay stands on all paths): at every minute a path has the pair at the listed strike nearest to its own forward (E34:102, the operator, 31 December 2026; until then nearest to its own index). A pair kept at one strike becomes an option deep in the money as soon as a path moves away, and its price then follows the index and hides what time takes. The rolling one shows the decay and never what a pair once bought or sold is worth; the page says so, and the straddle at one strike stays a chart of its own. Tests: on every path and minute it is, to the last bit, the call and the put at that path's strike; at the start it is the held pair; two strikes as near take the lower; beyond the listed strikes it is unknown. Control: keep the strike of the start.
  **Why the forward.** Options are priced from the forward, and with days left it can stand most of a strike step above the index. Two neighbouring straddles cost the same halfway between them as the *forward* sees it. Changed where the index is halfway, the pair jumps in price, on the paths and on the real day alike, and the chart shows steps that no market made. The real day follows by the same rule through a route of its own, so the replay outside this page keeps its at-the-money straddle, and so do strategies and runs. The Chain's marked row stays the strike nearest to the index. `price/rolling.rs`, `picture.rs` (`near_the_forward`), `start.rs` (`money`), `replay/whatif/money.rs`. Tests: where a path changes its strike the price moves by a fraction of what it does by the index; the real day's strike of a minute is the one nearest to a forward that was made; a candle is that of the straddle at its strike; the seconds and the volatility take the same strikes. Control: the index in the forward's place.
- **On another chart** (a premium, a straddle, an IV) the edges, the middle and the cloud are of that contract's own prices, and the three lines are the **same three paths** as on the spot.
- **The table of the lines,** under the spot: for each line and the real day the level at the close, the change, the lowest, the highest and the largest move within an hour; and the straddle that was at the money at the start, its strike kept: its price at the start, its highest and its lowest along the line, each with its minute, and at the close. Where a line ends says little about how far it ran on the way.
- **One more line** may be added, not two:
  - *a kind of ordinary day:* the path closing 200th, 600th, 1,000th, 1,400th or 1,800th of 2,000 **[p]**, called "falls clearly", "falls a little", "stays", "rises a little", "rises clearly";
  - *a target,* "25,127 by 12:00": the path nearest to it at that minute, bent so that it arrives: the missing part is spread over the minutes by the clock, so the zigzag stays. The answer says how large the bend is; larger than the usual move until then, it says "hardly any drawn path gets there, this one is pushed";
  - *a move by the close,* ±3%, ±5% or ±8%: the path closing furthest that way, bent in the same manner;
  - *a named extreme day:* its minutes from the same clock minute on, as they were or sized to today by India VIX; with its opening gap as the first move, if asked. Offered only for starts **after** that day.

| Named day | Opening gap | Whole day | India VIX the evening before |
| --- | --- | --- | --- |
| 20 September 2019 | +0.4% | +5.4% | 15.6 |
| 12 March 2020 | −4.0% | −7.9% | 31.5 |
| 13 March 2020 | −5.4% | +4.1%, after a rise of 12.6% within an hour | 42.3 |
| 23 March 2020 | −9.2% | −12.7% | 66.8 |
| 1 February 2021 | +0.8% | +4.9% | 25.3 |
| 24 February 2022 | −3.0% | −4.9% | 24.9 |
| 4 June 2024 | joins with its lock's opening | | |
| 7 April 2025 | −5.0% | −2.9% | 13.7 |
| 3 February 2026 | +4.9% | +2.5% | 13.8 |

**Events.** The rows of `market_events` mark the day. On a Budget day the answer warns that its paths are too calm (a Budget day's range is 2.4 times an ordinary day's; nine are too few to draw from) and offers the earlier Budget days as named days. An RBI day (0.94 against 0.84, hardly wider) and a day of election results carry the warning alone. A year without any event entered says "events of 2021 not entered". An event that nobody knew of before it came is told only from its own minute on: its description holds the words "outside the schedule" or "announced on the day", and its clock time behind them.

## The prices

- **A contract along a path:** the forward is the start's, moved with the index; the smile is the path's; the clock and the settlement average are [stage 1's](measure.md#the-definitions); the formula is `greeks::black76`. Shown to 5 paise, never below 5 paise. Beyond the last strike that traded at the start the smile is held level and the price is marked `beyond`, and as the time runs out a strike can leave that smile later: `beyond_from` is the first minute at which it lies outside on half of the paths or more; a volatility not above 0 gives no price, and is counted.
- **For all 2,000 paths:** only the contracts of the charts in view. **For the lines:** the whole chain.
- **Bid and ask:** the model's price is a mid. The spread for its strike distance, time left and speed comes from the measured table, once, 3 times or 10 times, as the page asks; each cell carries its days, and a cell with none gives no spread.
- **The halt:** the exchange stops the whole market when the index stands 10%, 15% or 20% from the previous close ([NSE's page](https://www.nseindia.com/static/products-services/equity-market-circuit-breakers); the builder confirms the table before coding): at 10% for 45 minutes before 13:00, for 15 minutes until 14:30, and not at all after 14:30; at 15% for 1 hour 45 minutes before 13:00, 45 minutes until 14:00, and for the rest of the day after; at 20% for the rest of the day; a call auction of 15 minutes follows each shorter halt. A path that reaches a halt ends there, `halted`: what the market does afterwards is not imagined. **It does not drop out of the count:** from there on it counts beyond all others on the side on which it ended, in the index, India VIX and every option, so no edge comes nearer at the very minute trading stops. Where the edge would fall on an ended path it is unknown, `halted`; a mean is unknown once one path has ended; a line may be a path that ended, held against the edge at the level at which it stopped, and its row names the minute. The named days of 13 and 23 March 2020 show the real halts.
- **Why a price moved,** for one contract on one line or on the real day, in rupees: [the forces](#the-forces-in-rupees).
- **Priced in against what came:** the move the at-the-money options priced from the minute to the close, and the move the line made, the root of its summed squared 5-minute moves, both by the clock: "this path moved 1.4 times what the options priced". For one line or the real day, **never averaged over the paths**.
- **The table:** index moves of −8, −5, −3, −2, −1, 0, 1, 2, 3, 5 and 8% against at-the-money volatility at 0.8, 1, 1.25, 1.5 and 2 times **[p]**, at the pointer's minute, every cell priced in full.

## The marks for paths and prices

**The days:** 2020 to 2023, 2025 and January to August 2026, about 1,410, each drawn from the free days before it; then 2024, once. **One start a day,** 09:45, decides the marks **[p]**: one day is one observation.

**A test every 30 minutes** (the operator, 26 December 2026): the same is asked from every half hour after the open, 09:45, 10:15 and so on to 15:15, twelve starts, each with a table of its own, B1 to B8, B10, B11 and C, with its days. The eleven after 09:45 are shown apart and never added to it or to each other, since starts of one day overlap and are not new observations. They run with the variant chosen at 09:45. A start is asked only about times up to the close, and a time that falls on the close counts once, as the close: so 60 minutes are asked up to the start at 14:15, and at 15:15 only the close is left. In the months when the index stops at 15:15 there is no start at 15:15.

**The groups** are formed only by what was known at the start: India VIX (three equal parts, their limits taken from the days before), trading days left (0, 1, 2 or more). Never by what happened afterwards. Time of day is shown apart. Budget, RBI and election days stay in every mark and are shown apart as well.

**B. The paths,** at 60 minutes and at the close:

| # | Mark |
| --- | --- |
| B1 | **The 90% range holds in 85 to 95 of 100 days,** over all days and in every group of at least 140 days. Fewer: the band a perfect tool would meet 19 times in 20, and the words "few days" |
| B2 | **The 50% range holds in 45 to 55 of 100** over all days and in every group of 400 or more |
| B3 | **The edges,** at 15 minutes, 60 minutes and the close: the real level is outside on 1 of 100 days a side. **The lower and the upper edge each by itself,** over all days and **in each India VIX group by itself.** The limit is the common one of the marks that rest on luck ([below](#one-limit-for-the-marks-that-rest-on-luck)): 4 to 28 of 1,410 days a side, 0 to 13 of 470. Outside the narrower band of 99 in 100 (5 to 24, 0 to 10) it is named "to watch" |
| B4 | **Fast days** (measure.md's meaning) are not judged by 1 in 100: they were picked for being fast. The number of real fast days that close outside the edges is compared with the number expected from the tool's own fast paths from the same starts, by the common limit; to watch outside 19 in 20 |
| B5 | **The cloud is sharp, not only right.** A cloud wide enough holds any mark. The average miss (CRPS) is lower than that of two simple clouds: a bell curve at India VIX, and past days unscaled. Shown beside, judging nothing: a bell at our own size, and no move at all |
| B6 | **Whole days look like real days.** For each start, five things of the rest of the day: the worst hour, the best hour, the largest way there and back, the range, the size. Each real day falls below the paths' 5% line and above their 95% line on 5 of 100 days, by the band of B3 **[p]** |
| B7 | **Misses do not come in a row.** Days outside the 90% range one after the other are no more than luck gives (the common limit, the days put in random order; to watch above 19 in 20; fewer than by luck is no fault), as banks test it ([Christoffersen](https://doi.org/10.2307/2527341)). A tool that is right on the year and blind for a whole sell-off fails here. First look: 10 such pairs, luck gives 9 to 23 |
| B8 | **The cloud widens as the day does:** the mean size of a 5-minute move in each half hour, real against paths, within 10% **[p]**. In the real days it is 2.1 times the usual in the first quarter of an hour, 0.8 at noon, 1.1 in the last half hour |
| B9 | **Expiry day and the strike with the most open interest:** the number of expiry days whose last half hour averages within 0.2% of it, from 14:00, lies within what the cloud says, by the common limit; to watch outside 19 in 20. First look: 131 of 290 days, the cloud says 119 ± 15, so no pull is found; the S&P 500 [shows none either since 2016](https://harbourfrontquant.substack.com/p/from-pinning-to-amplification-evidence). If it ever appears, the paths of expiry days have to learn it |
| B10 | **Days that turn come as often:** the number of days that fall or rise hard and take it back ([what counts](#days-that-turn)) against what the paths say, each day its own share of the 2,000. It passes within the common limit; to watch outside what luck allows 98 times in 100 (ENG-44) |
| B11 | **After the turn volatility cools as widely:** the 60 minutes after a hard fall's low, and after a hard rise's high, against the rule; each real day among its own paths, falls and rises each by themselves (ENG-44). It closes only what the page shows of premiums after a turn, never the gate |

**The blind test,** beside the marks **[p]**: someone who does not know the days is shown six rests of a day, one real and five drawn, thirty times over, without date and price level, in percent only. Picking the real one by luck succeeds 5 times; 10 or more, and something in the paths still gives them away, and is looked for. A small classifier does the same with all days. Neither is a gate: they say where to look.

**C. The paths with prices.** From the real chain at 09:45, on days with 0 and with 1 day left: the at-the-money straddle, the puts 1% and 2% below and the calls 1% and 2% above **[p]**, each against its real price at 60 minutes and at the close if it traded in that minute; at the close of an expiry day against [its settlement](#the-close-of-an-expiry-day). Prices are read in ticks of 5 paise, on a path never below one, and a real price that equals many of the paths' takes a place among them by lot. B1, B2 and B3 in the same numbers, the two groups of time left each by itself.

**Prices with 2 days left or more** are drawn on the page on most days of a week, and no mark here covers them. So the part `prices_later` of `check whatif paths` (`priced_later.rs`) holds the same five prices against the same limits on those days, all together and for 2, 3 and 4 or more days left, with how many rupees the real price lies over the paths' middle. **It is told and judges nothing:** it opens nothing, and no form is chosen by it. What it says decides the page's words alone, which know three cases: tested and held, tested and not held, not tested.

#### The close of an expiry day

There the real price is the settlement, not the last trade (the operator, 29 December 2026, ENG-53). The exchange pays the mean of the index over the last half hour against the strike, and that is what the paths say of it too; a last trade is what someone gave to be rid of an option, and says nothing of the index or of volatility. So, in `priced_seen.rs`:

- the day's own index, minute by minute, is priced as if it were a path, and its value at the close is the real one, 0 included; ties take their place by lot, as everywhere in C;
- only on expiry days and only at the close: every other end and day keeps the traded price;
- the limits of C stay, for every option and group;
- the last trades stay in the report, [beside the middle of the paths](#where-the-width-of-the-prices-comes-from), and judge nothing.

`expiry_day_closes_by` stands in the report, beside the swap and in `free_days.json`, so that two runs judged differently are never laid side by side; an answer without it opens no locked day.

**What passes, what is only trusted less:**

- **Gate B asks for the marks over all days together.** There are many checks: a tool that is right by construction would miss at least one of the group marks in about 1 try of 3. So a group closes only itself.
- **A group that fails is not shown as trusted:** its cloud carries the warning of [page.md](page.md#words) until it has passed on unseen days. If the calm group fails at an edge, that is the first thing to mend, since nobody should learn from a calm cloud that is too tight.
- 470 days can miss a mistake: an edge really crossed 2 times in 100 would still pass in about 9 of 10 tries. Over all days it passes in about half, but then it is named "to watch" in half of those. So the report always prints the counts, not only pass or fail.
- **At some moment of the day** a perfect tool's edges are crossed on about 1 day in 7. The page says so.

#### One limit for the marks that rest on luck

Seven marks compare a count with what luck allows: B3, B4, B6, B7, B9, B10 and C3. Each had a limit of its own, 95, 98 or 99 in 100, and there are so many of them that a tool right by construction passed gate B and the prices together in 73 of 100 made-up tries. **They share one limit now: what a perfect tool meets 999 times in 1,000** (the operator, 27 December 2026, ENG-48). A right tool then passes in 95 of 100, one whose moves are 7% too small in 12, one that is blind for one day in 20 in 11, and one 15% off, either way or on falls alone, in none.

The old limits stand beside the new one and judge nothing: a mark between the two is named "to watch", `narrower_band` holds the old limit, and the report's first line says how many marks hold by the wider limit alone. The marks with a fixed width (B1, B2, B5, B8, the hour after, C1, C2) stay as they are, and so do the checks with rules of their own ([the cooling](measure.md), the small moves, the ten closest, the peaks, the last half hour). This was fixed before any real day was judged.

**What may open 2024 stays as gate B has it: the index's marks and the prices' (B and C) together.** On 29 December 2026 the paths of the index held on the open days and the prices with 0 or 1 day left did not. Whether 2024 may then judge the index alone, and whether a page may come out with a warning beside such prices, is the operator's to say, just before the opening, and nothing in the program lets an answer without C open a locked day until then. If it is allowed, the prices along the paths stay unread there and are named as unread, in 2024 and in the days from 1 September to 24 December 2026 alike, until a form has held them on the open days; those two together are about 130 days with 0 or 1 day left. One hint is not kept back: marks A read the premiums of 2024 for the rule, so whoever makes that form will know how the rule did there. That says something of the smile's tilt and nothing of the paths' width.

**The rule for failing (D)** holds here too: 2024 is opened once for this question, by `paths_2024`. The command is `check whatif paths --question paths_2024 --answered <free_days.json of the free days> --openings <file> [--open]`. Without `--open` it says what it would judge and opens nothing. It takes the form that was chosen on the free days and chooses none; an answer that did not pass, or that came from another rule, past or build, is refused. Each day of 2024 draws from every day before it, those of 2024 opened with it included, as a live day would; beside it stands the same with the year's own days left out, and judges nothing. This was fixed before the opening. The answer is written as `answered.json`, in the form the server reads beside the installed rule.

## What the research adds

Decided by the operator on 26 December 2026 (ENG-36), from both sides' research. Each part is kept only if it passes; what each one was tried on stays with the reports.

**The rule for every new force.** On years it was not made from, it either lowers the average miss by at least 1% in 90 of 100 redraws, or it makes the paths pass a judging table they failed without it and makes the average miss no worse: the upper end of its 90% range is at most +0.5%. In both cases both edges hold, each by itself. Among those that pass, the one with the least miss.

### The two tables that judge

1. **The next hour after a fall and after a rise.** At every half hour from 10:45 whose last 60 minutes and next 60 minutes lie in the day, the last hour is a fall or a rise if the index went at least one usual hour that way, a quiet one otherwise. The size of the next hour after a fall against that after a quiet hour, after a rise against a quiet one, and after a fall against after a rise: **each within 7.5% of the real figure.** Then the same three once more **only where two runs meet, each within 10%:** most of the hours read lie inside one past day, which brings its own memory, so paths that forget would pass with long runs. Controls: runs drawn at random must fail; whole past days in one piece must pass. On redraws a right tool passes the joins in 99 of 100, one that remembers half in 4. In 2024 it fails only if the whole range of redraws lies beyond the limit.
2. **The way back after a fast move:** the four counts of [T45](#t45-how-often-the-peak-comes-back), with a table by the time left beside them.

Shown, judging nothing: what volatility adds after a fall and after a rise; the melt of an expiry day by half hours; the late swings of cheap options on expiry day.

**A third one judges beside them:** B10, [the days that turn](#days-that-turn). A form may be chosen because it passes B10 where the plain paths fail it, by the rule above.

### Days that turn

The operator, 26 December 2026 (ENG-44): "Prepare What if for two-phase days like 22 December: a hard fall (or rise) and a full turn back, with volatility cooling faster than the rule." Such turns must come on the paths as often as on real days, volatility must cool after them as widely, and the page shows how many paths turn and what a put and a call are worth on them. What counts and both marks were fixed before a real day was counted ("Yes, use them."). They were tried on made-up numbers alone.

**What counts,** the same words for a real day and for a path, on minute prices, from the start to 15:15; 09:45 decides, the other eleven starts are shown apart:

- **U, the usual day's move:** India VIX at 09:45 over the root of 250, for the day and its 2,000 paths alike and at every later start, so "hard" means as many points at 13:45 as at 09:45. Where the page lets a start lie before 09:45, it is India VIX at that start.
- **The leg:** the largest fall between any two minutes after the start, the high first, in logarithms. **The way back:** the highest point after the low, less the low, over the leg.
- **A turn down and up:** a leg of at least 0.75 U and a way back of at least 0.75. **Up and down** is the mirror of it. A day may have both.
- What came before the start plays no part: a path knows only what comes after it.
- **Shown, judging nothing:** the whole table of legs of 0.5, 0.75, 1 and 1.25 U by ways back of 0.5, 0.75 and 1; both sides apart; by days left and by India VIX's three groups.

**B10, as often.** The number of days with a turn, either way, lies within the common limit, worked out from each day's own share of its paths. On 1,410 made-up days of which 268 turn that is 221 to 317: turns a fifth more often than the paths say pass 40 times in 100, a fifth less often 32, a quarter more often 14. Between that and the band of 98 in 100 (234 to 302) it is named "to watch". An error of a tenth it would mostly miss, and the report says so. **It belongs to gate B:** paths that turn too often or too rarely are wrong paths.

**B11, as widely.** For each hard leg, turned back or not:

c = ln(height at the money 60 minutes after the low) − ln(what [the rule](measure.md#the-definitions) tells for that very way of the index, from the height at the low)

On a path c is read in the same way. The rule is in both, so what is compared is what the rule leaves over: whether real days stray from it after a hard leg as far as the paths do.

- **When:** the low lies by 14:15; on an expiry day before 14:00, since 60 minutes later volatility must still be readable, and from 15:00 it is not.
- **Where the real c lies** among those of the day's own paths with a hard leg to the same side, by rank: with n such paths it is below their 5% line if it is among the lowest 5 in 100 of the n + 1. Above the 95% line and inside the middle half likewise. A day with fewer than 100 such paths is counted and not judged.
- **Six counts,** falls and rises each by themselves: below, above, in the middle half. Each passes within what a right tool meets in 99 of 100 tries; with 240 days a side that is 4 to 21 at an edge and 100 to 140 in the middle. All six hold for a right tool in 96 of 100. Days that spread a quarter wider than the paths pass in 6, two fifths wider or three tenths narrower never.
- **If it fails,** the page shows no premiums after a turn, with the reason, and everything else stands. Nothing is mended by hand for it; a form that passes the other marks and mends it may be chosen by T21's own rule.
- **Shown beside it:** the same after 30 minutes and to 15:15 (14:59 on an expiry day); turned and not turned apart.

**A join can lose the cooling.** Inside a run the past day brings it along; where a run ends at the low the next one does not know of it. So the paths' own c is shown with a join in the hour after the low and without one. That needs no real day, and is read as soon as there are paths.

**A start just after the shock.** For the later starts the same c is shown for a hard leg that ended in the hour before the start, and for this table alone the leg may begin at the opening price, since some shocks come in the first minute. It judges nothing: [the cooling](measure.md) after fast moves has a check of its own (T44).

**2024** is judged by the same marks, with bands of its own size, once, with the rest of gate B. 22 December 2026 is judged by nothing, as every day opened for study.

### Three things to look for on real days

The operator, 27 December 2026: "Instead of just luck, let's include, bad luck, anticipation, trap, or any other factors that you seem viable in market scenarios." Bad luck has its mark: misses that come in a row (B7). Three are looked for on the open days of 2020 to 2023, 2025 and January to August 2026, index and India VIX alone, and defined here before one is counted. **What real days do not show more often than the paths is left out,** however good the story is. Each is a count of real days against the paths' own share, by the common limit, falls and rises each by themselves; none of them belongs to gate B.

- **Anticipation.** On a day with an hour known beforehand (every kind of event with a planned hour together, since one kind alone has too few): the size of the index's moves in the 60 minutes before it, and in the 60 minutes from it on, each against what the clock and India VIX expect; and India VIX from 60 minutes before to 5 minutes before, and from there to 60 minutes after. The same minutes of the ten nearest days without an event stand beside it.
- **The trap.** After 10:15 the index leaves the range of the day so far by at least 0.05 U ([U](#days-that-turn)), and within 60 minutes stands beyond the middle of that range. The first such break of a day on each side counts, breaks after 14:15 do not. Counted: how many breaks fail in this way, and how far the index stands from the middle 60 minutes later.
- **Forced closing.** The size of the last 60 minutes, and its direction against that of the day, on days that stood at least 1 U from their opening price at 14:30, against the days that did not. Expiry days apart, monthly ones apart from both, since their last half hour has a size of its own already.

**How it is counted, E34:94** (`breaks.rs`, `last_hour.rs`, `planned.rs`, the part `real_days` of `check whatif paths`, from the picture of 09:45). A path is set behind the day's real morning, so the range and the opening price are the day's own.

- *The trap:* for each side, on how many days the range is left, against the share of the day's paths that leave it; of the days that leave it, how many breaks fail, against the paths that broke to that side; and where the index stands 60 minutes later, by rank among those paths. A day with fewer than 100 such paths is not judged.
- *Forced closing:* each day beside its own paths that stood at 14:30 on the same side of the opening price and as far, a day's move or less: on how many days the last 60 minutes were larger than on the middle path, and on how many they went on the same way. A day whose index ends before 15:30 has no whole last hour; such days are left out and counted.
- *Anticipation:* a path knows of no event, so it moves by the clock and India VIX alone. On how many days with an event the 60 minutes before the hour and the 60 from it on were larger than on the middle path, India VIX's change over both, and the same for the ten nearest days without an event. The events come from `--events <file>`, rows as `market_events` holds them, never from the admin rows, whose fingerprint belongs to the rule. A day with two planned hours has none, and stands on neither side. Only an hour that was known beforehand counts: an event announced on the day, outside its schedule, or with no hour named is left out of the file. *Before an event at 10:00* a path has only the 15 minutes from 09:45, so those are asked there, on the day and on the ten beside it, and India VIX's change is read from 09:16 on; under 15 minutes nothing is asked. The report says how many events have how many minutes before them, `days_by_minutes_before`.

Tests: a break by hand, at a twentieth, at 14:15 and a minute later; falls as the mirror of rises; days that fail as often as their paths pass, days that fail half as often again do not; the ten nearest days leave out any with another event. Control: take the middle of the whole day's range.

A strike that pulls is asked by B9, and a market that thins out in a fast move stands in the table of spreads, which is measured by speed. So neither is asked twice.

### A path that remembers

A run joined to another day's forgets what has just happened, and after a wild hour the next one is wilder, more so after a fall. **One formula, asked again at each run's start, above and below the line:**

size = V · exp(c₀ + c₁·ln L + c₂·ln D + c₃·fall + c₄·rise + c₅·yesterday + c₆·week)

L and D are the size of the last 60 minutes and of the day so far against the usual for those minutes at India VIX V, **both read in one-minute steps** from 09:16 on (the root of the sum of the squared one-minute moves; the step from the opening price is left out); fall and rise the last hour's net move, in usual hours, at most 6. The run is the past day's minutes times the size on the path, divided by the size the same formula gives **that past day at that minute:** inside a run the past day brings its own memory, at a join the formula does, and nothing is counted twice.

- **The numbers lie on a line and are made anew each day** (settled on 26 December 2026 on free days, from the index and India VIX alone, before a path was built). Each number is a straight line in the time of day the start lies at, since the picture is made anew every minute and a line has a value at each. It is made each day from the days before, a day's weight halving after 125 days read. A set of its own for the length of a run. This takes the formula's place in every variant; it is no eleventh one.
  - *How it was chosen:* eight were named and no ninth, one set for all starts or a line, each made once a year, or each day with a weight that halves after 60, 125 or 250 days. Judged was not the best of the eight looked up afterwards, but the one that each year's earlier years would have chosen, against one set made once a year. One reading decided: the miss of the size, in usual sizes, next hour and rest of the day added up. It had to be at least 1 in 100 less in 95 of 100 redraws, with none of the four readings (both spans, the size and the squared miss of its logarithm) by itself more than 0.5 in 100 worse.
  - *Past days are read with the numbers of the day itself,* above and below the line alike. With each past day's own numbers a past day would not give itself back.
  - *2024* is walked through day by day with both, this one and one set made once a year. What is expected is written down with the reports before it is opened. It stays unless the yearly set misses at least 1 in 100 less in 95 of 100 redraws; then the yearly set stands and it is told. It decides this one force, not gate B. Shown afterwards, deciding nothing: 2025 once more, with 2024 among the days both learn from.
- **Two forms go to T21 beside the eight:** runs of 60 minutes, with one more number for the path's own height of volatility against what is usual for the hour; and runs of 120 minutes without it.
- **What is usual for the height:** its logarithm lies on one level for each of 0, 1, 2, 3 and 4 days left, with one slope on the logarithm of India VIX, made each year for every half hour from the days before; between two half hours a straight line. The number stands for the logarithm of the height less that. At a join it is the path's own height, and in the divisor the past day's at that minute, from the table of past minutes; a past day without one lends no run to this form.
- **Bounds:** what comes in is held within the range of the days it was made from, and c₁ + c₂ (and the number for the height) stay below 1 at every minute of the day, so that no path runs away. A line is held level before the first and after the last start it was made from.
- **A spare, no form of its own:** if the longer runs win and fail at the joins, the formula is asked again each half hour inside the run.

### A start before 09:45

The numbers of the size are made from starts at 09:45 and every half hour after it, and every test starts there. A line is held level before the first start, so from 09:20 to 09:45 the day so far weighs as much with five minutes behind it as with thirty. **Asked: does it deserve a smaller share there?** (`early.rs`, `early_report.rs`; `check whatif early --past <folder>`, which reads the days of the past alone, draws no path and writes `early.json`.) Nothing of the engine changes by it.

- **The share.** What the size owes to today, its part of the last hour, of the day so far, of the fall and of the rise, is multiplied by n/(n+k) over 30/(30+k), n the minutes since the opening. One number k, so that the share rises by itself and is 1 at 09:45. Asked are k = 0, which is the size as it is, 15, 30, 60 and 120, and no share at all.
- **The miss** of a start is the distance, in the logarithm, between the size told and the one that came until the close; that of a day the mean of its three at 09:20, 09:25 and 09:30.
- **k is chosen for each year on all days before it,** the one with the least miss. Judged are the years from 2020 on. A day that lacks one of the six starts is left out and counted, as the first after a day that is not held, since the evening's India VIX is missing. **The command itself reads no locked day and none after the locks' end,** whatever the folder holds, and the report counts the days it read and names those it did not.
- **It passes** (settled on 30 December 2026, before anything was counted) when the chosen k misses at least 1 in 100 less than the size as it is in 90 of 100 redraws of the days, less in more than half of the years, and at none of the five starts from 09:20 to 09:40 more than 0.5 in 100 worse.
- **If it passes, it is the operator's to say** whether it is built, since the engine was judged as it is. The share would then hold for today and for each past day alike, and from 09:45 on every picture would stay the same to the last digit, with a test that says so.

Until then the page says it: [the tab Basis](page.md) names how little a picture before 09:45 rests on.

### Paths that differ in how lively their day is

The operator agreed to this on 29 December 2026 (ENG-52). Real days differ in how lively they are, more than their first half hour and India VIX say; a path put together from many past days tends to the middling. Four forms are asked beside the plain one, `plain_60`, and no fifth. They were written down here before any of them drew a judged day.

**Where a run comes from, in all four.** The index's minutes and India VIX come from **any past day**, by the weight of India VIX as before. Volatility's own part, the forward's gap, the tilt and the bend come from a second past day, one **with the same time left**, drawn by itself with the same weight. The size of an expiry day's moves does not ask how many expiry days there were; what a smile does in its last hours does. Both groups have at least 100 days, or nothing is drawn.

| Form | How a day is held together |
| --- | --- |
| `every_day_60` | nothing more: runs of 60 minutes |
| `whole_day` | one past day for the index of the whole rest, no join at all, and one for the volatility of the whole rest, read anew every 120 minutes, since the rule is never asked for more |
| `like_120`, `like_60` | at a join the next run comes from a day that had been like the path so far; runs of 120 or 60 minutes |

**What "like" means.** Three things are read at the join, on the path and on the past day at the same minute, both since the minute the picture is made at and both beside the size each was expected to have there:

- the logarithm of the size of the last 60 minutes, or of the minutes since the start where there are fewer;
- the same of all minutes since the start;
- the net move of the last 60 minutes, in usual hours, held within 3.

A past day's weight is that of India VIX times exp(−½·Σ(difference ÷ width)²). The widths are 0.15 for the two sizes and 0.5 for the move **[p]**; where fewer than 30 minutes have gone they are √(30 ÷ minutes) times as wide, since a size read from few minutes is mostly luck. They were fixed on the public index minutes of the free days up to the end of 2022, never on a later one, and of two that did equally well the wider would stand.

**The same dice.** A path tries past days in its stream's order, as before. After 1,000 it has refused, all three widths are doubled and it tries the next 1,000, six times at most; then India VIX alone decides. So a day like few others borrows from days a little less like it, and none is drawn over and over.

**Which one stands** is decided by [the rule for every new force](#what-the-research-adds), word for word, against `plain_60`, on the free days of 2020 to 2022 on which all five were drawn. The judging tables are B6 and [the next hour after a fall and after a rise](#the-two-tables-that-judge). Whole days are drawn again 2,000 times. What `every_day_60` does beside `plain_60` is told first. Where `whole_day` misses least and `like_120` passes with less than half of one in 100 more, `like_120` stands, since 2,000 paths of whole days are only as many different days as there were. If none of the four passes, none is judged.

**Shown beside, judging nothing:** B3 and B6 by days left; B8 by days left, its last half hour with it, because an expiry day has hours of its own and the minutes lent by other days bring theirs; and how many past days a start could draw from, both groups, the middle day and the least, by days left. If the hours of an expiry day are off, the lent minutes are scaled by the clocks of the two kinds of day, which are there already, and by no new number.

`behind.rs`, `like.rs`, `paths.rs`, `judging.rs`, `force.rs`, `choice.rs`. Tests, on a made-up market whose days differ in how lively they become after the start: the paths of `every_day_60` are of nearly one size, those of `whole_day` and `like_120` as unlike as the days are; where all days are equally lively no form makes the paths differ; a run's index and its volatility come from the two days named; the picture a minute later keeps most paths' days; a stream that finds no like day widens and ends; the rule for a new force by hand, on its two ways and just beside them. Control: let the like day be chosen by the hour after the join.

### The smile's day, chosen by the index's run

E34:93. Since a run's index and its volatility come from two past days, a hard fall no longer brings its cooling along: the own part of volatility belongs to what the index did in the same minutes. So the day that lends the smile is drawn, run by run, among those with the same time left by how like **its** index run is to the one the path has just been given:

- the logarithm of the size of the run's one-minute moves, and its net move held within 3, both in what was expected of that day for those minutes;
- the widths, the wider ones for a short run, the dice and their widening are those of [a like day](#paths-that-differ-in-how-lively-their-day-is), and no number is new.

The index keeps its days to the last bit. Two forms are named by it, `whole_day_with_a_like_smile` and `like_60_with_a_like_smile`; the choice among the four forms never asks them, `--variant` with `--days` does.

**Mark, written before it is run:** B11 holds in all six counts, and no mark of B or of the hour after a fall and a rise that holds without it fails with it. C is read beside it. **The trace:** the spread of the cooling on the paths, with a join in the hour and without one, comes back to what one day lending both had. If it does and B11 fails all the same, the reason is another one. Shown beside: how many different days the smiles of a run really came from, the run with the fewest, since hard hours have few like them on expiry days.

Tests, on a made-up market whose volatility rises with the index, against the rule: on the paths volatility's own part goes with the path's moves, and without the form it does not; the index is unchanged; a minute later most paths keep both days. Control: compare with the smile day's run an hour later.

**Run on the open days on 29 December 2026: not passed.** `whole_day`, the form that stands, keeps its plain smile.

### The own part, by the lender's own clock

E34:92. A past day lends a path what the rule missed on it: its real volatility over the rule's answer to that day's index. How much time was left at each of its minutes is told by the clock, and the clock learns. Read by today's clock, a day of long ago brings along what the years changed in the clock itself, as if the rule had missed it. So in this form **a lender's volatility is read by the clock of its own day:** the one made from the days before it, as a judged day's is. A day from before the first clock lends no volatility; how many there are is counted.

Nothing else changes: the dials are those of today's rule, the index and its days, the sizes, the small moves and the dice stay to the last bit, and a path's prices are told by today's clock as before. Four forms are named by it: `whole_day_by_its_own_clock`, `like_60_by_its_own_clock` and both with [a like smile](#the-smiles-day-chosen-by-the-indexs-run). The choice among the four forms never asks them; `--variant` with `--days` does.

**Mark, written before it is run,** for the two forms without a like smile:

- the straddle after 60 minutes stands within the middle half (C2) in the group of 0 or 1 day left;
- no mark of C that holds without the form fails with it;
- no count of B11 that holds without it fails with it;
- every mark of B but B11 is the same to the last count, or the program is wrong.

The first seed judges, the four others are shown beside it. The mark asks for the middle; the width is not what this mends. The two forms with a like smile are run only after a mark of their own is written here.

Tests, on a made-up market whose clock changes half way: a day lends exactly what it lends when it is told by its own clock, and its index is unchanged; a day without a clock of its own lends no volatility and still lends its index; on whole paths the index and its days stay the same to the last bit and the height does not. Control: today's clock in the form.

**Run on the open days on 29 December 2026: not passed for `whole_day`,** which goes on by today's clock. The two forms with a like smile get no mark and are not run, and no further form of the paths is tried on these days.

### A day that began alike

The operator asked on 30 December 2026 whether the paths should be uneven, falls and rises apart, by the day that is under way. Three ways were written down with their marks before any of them drew a judged day, each of them `whole_day` with one change, and no fourth and no mixture:

- **a day that began alike:** past days whose morning was like today's weigh more;
- **two sizes:** a past day that fell from the start on is brought to today's size by a slope of its own, and one that rose by another;
- **signs in the size:** the opening gap and yesterday's move enter the formula of the size, each one number for down and one for up.

They were tried on the closes of the open days, every past day with its exact weight, by two programs written apart. A form holds if its distance from the real closes is smaller than that of `whole_day` in usual moves and in percent, neither side worse by over half of one in 100; if it stays so in 80 of 100 redraws of whole weeks and in more than half of the years; if it beats 98 of 100 of the same form with the days' mornings, ways or signs shuffled; if the share of paths below the start stays within one in 100, on calm, mixed and lively mornings apart; and if 100 different days still stand behind the paths. The first way passed. The two others did not and are not built.

**The form `whole_day_with_a_like_morning`.** A past day's weight is that of India VIX times exp(−½·Σ(difference ÷ width)²) over two things, read today and on the past day at the minute the picture is made at:

- the logarithm of the size of the moves since 9:16, beside the size India VIX and the clock of its kind of day lead to expect by then. There are two such clocks, one made from the expiry days before the day that is drawn and one from the others, with the memory of [the size formula](#a-path-that-remembers);
- the way since the evening before, the gap with it, in usual moves of a whole day, held within 3.

The width of each is one and a half times its spread **[p]** over the past days that hold every minute from there to the close. So nothing is fitted, and where the first minutes say little about a day they say as little about every other one. At 9:16 nothing has moved yet, and the way alone is asked. A past day whose evening before is not held has no weight.

**A morning like few before it.** Where fewer than the 100 past days a picture needs began alike, the whole picture is drawn as `whole_day` draws it: the wildest mornings are the ones on which it is wanted most. The report names these days for each start.

Everything else stays: the sizes, volatility's own days and their weights, the dice, the night. A path whose day breaks off goes on with another that began alike. `whole_day` stays the form that is drawn, to the last bit; the choice among the four forms never asks this one, `--variant` with `--days` does.

**Mark, written before it is run in the engine:** of the deciding marks of B and C that hold for `whole_day` on the open days, none fails with this form, in any of the five draws. Starts before 9:45 are shown beside it and judge nothing: `early_starts`, a part of `check whatif paths` that is run only when it is named, tells the five from 9:20 to 9:40 as every half hour is told. If the mark holds, the operator says whether this form is drawn from then on.

`behind/morning.rs`. Tests, on a made-up market whose expiry mornings are livelier: the weights as reckoned by hand, on an expiry day and on others; no minute after the start is read, on the past day either; the first minute; a day without its evening; every run's index days by the new weight and the smiles' days by the old one; a minute later most paths keep their day; a morning like none before it is drawn as `whole_day` draws it, to the last bit, and is named. Control: read one minute more.

**Run on the open days on 30 December 2026: not passed.** `whole_day` stays the form that is drawn, and nothing is asked of 2024 about this one. Falls and rises stay as uneven on the paths as they were on the past days themselves, since each path is one of them; what was tried here is whether the morning of the day under way tells more, and it isn't shown that it does.

### Small moves that fade

The forward's gap to the index, the tilt and the bend of the smile wander, but not without end: what they stand away they partly come back. Added run after run they would grow too wide. **Only the height is added run by run.** For the other three:

value(u) = the past day's own at u + 2^(−(u − s) ÷ H) · (the path's at s − the past day's at s)

with s the run's start, each measured from its own day's mean so far; H, the time in which a stand-off halves, is made from the days before, for each of the three, expiry day apart. No jump at a join, no growth without end. In the settlement half hour the gap counts only for the share still open.

How it is read:

- **The index's cloud stays as it is,** to the last bit. The three move an option's price along a path, and from the second run on the volatility's answer reads the path's own tilt.
- **Today's mean so far** is made from today's own marks, every five minutes, as a past day's is; without a mark so far the stand-off is nothing.
- **From a bend the usual growth of the bend with the clock is taken first,** on the past day and today alike, for the rule adds that itself.
- **How far out:** the tilt's change counts to two usual moves from the forward and the bend's to one, for so far each is measured **[p]**; further out the change stays level, and beyond the last traded strike too.
- **A mark that is missing** holds the last one known, so no past day is lost for it; after 15:00 of an expiry day the tilt and the bend stay what they were.
- **H** is the one, of 31 from 5 minutes to three days, that misses least when a stand-off is carried on for 15, 30, 60 and 120 minutes, over the past days of the same group.
- They take no room for each path and minute: a path knows its past day, and the three are read there.

They make a single price right and not the cloud, so they have **a pass of their own:** their spread after 15, 60 and 120 minutes and at the close within 15% of the real one, by days left, on years not used; marks B and C no worse. The bend also: options 1 to 3% away missed by at least 10% less in 90 of 100 redraws, near ones no worse. Control: added run by run, which must fail.

### The forces in rupees

What the index, the time, volatility, the smile and the futures gap have added to a premium or taken from it since the start, on the real day and on each line. **Minute by minute:** each minute's change is priced in full, one force after the other, once in an order and once in the reverse one; the mean is that minute's share, and the minutes are summed. So the parts add up to the price at every minute, no part hangs on the order, and nothing already said is rewritten. **Gamma is named inside the index's part:** what the index did beyond delta × move. In the settlement half hour a move counts for the share still open. A minute without a trade is one longer step, and marked. On the real day after 15:00 of an expiry day volatility cannot be read, so time and volatility are one row. The three parts of [the peak](#t43-the-peak-and-what-it-takes-now) are read from the same sum. Never averaged over the 2,000 paths.

**It has to pass:** the parts add up to the price to the paisa at every minute; each lies at most ₹0.10 from the mean over all orders; for a bought option gamma never falls and time, interest aside, never rises. Control: one step from the start.

### What the report shows beside the marks

None of it judges; no number may be chosen by it. `by_kind.rs`, `waking.rs`, `closes.rs`, `paths/different.rs`.

- **70 of 100 means 70:** for each start, on how many days the market lay below the level that 10, 30, 50, 70 and 90 of 100 paths stand below, after 15 minutes, after 60 and at the close. One line in `paths.txt`, for the close from 09:45. A tie counts half.
- **By kind of day,** each known at the minute the picture is made at: opened far below, near or far above the evening's close (half of a usual day's move by India VIX **[p]**); calm, usual or lively so far (the size since the open under 0.8 or over 1.25 of the usual one **[p]**); an expiry day or none. For each its days, those beyond either edge, those outside the half, and the miss beside that of a bell at India VIX. A kind with few days says little, so its count stands first.
- **The whole day by year** (`by_year.rs`): for the five things of B6, on how many days of each year the real one lay beyond the paths on either side. Years that lean to one side ask for another look at the size formula, not at how the days are drawn.
- **Mornings that woke** (`waking.rs`, `mornings_that_woke` at every start; asked for on 30 December 2026). A start is *calm* where India VIX lies under its middle of the 60 days before at the same minute, and the size of the moves since the open under its own middle of the same days; *lively* where both lie above; *mixed* elsewhere. The rest of a day *woke* when the size of its one-minute moves up to the close is above the middle of those 60 days, and a path is held against the very same line. For the three kinds of start apart, and always beside what the paths said for the same days: how many closed beyond the outer 5 and the outer 10 of 100 paths, below and above; how many woke; of those, how many closed below the start; and the same **by weight,** each day counted by the square of its move from the start to the close, with the part that the largest day alone brings. The range of 95 in 100 that luck gives a right tool stands beside every count. Where the 60 days reach back more than 120 days of the calendar there is no middle, and the start is left out **[p]**. A path that follows one whole past day brings along what goes with what within a day; how quiet this morning was does not choose that day. The table says whether that matters.
- **One line a day and start** (`closes.rs`, `closes.csv` beside `paths.json`, on the server like it): the real move to the close beside the paths' 1, 5, 10, 25, 50, 75, 90, 95 and 99 of 100, their mean, the mean beyond each outer 5, the share that ends below the start, and how many different past days lie beyond each outer 5; with the index, India VIX, the days left, the opening gap and the size so far, all known at the start. Moves are natural logarithms, the gap is in usual days' moves. A count at an edge takes a day just beyond it like one far beyond it; from this file any run can be held against another by how far, up and down apart, without being made again.
- **How many different past days** a picture rests on: one over the chance that two of its paths took the same day for a run. The days nearest in India VIX are drawn more often, so this is fewer than the days there are. The page says the run with the fewest, and the judging run says the middle and the least of that number over its days, `different_days_drawn` and `different_smiles_drawn` under the past days.

## The redraw, and its budget

| Work at 09:45, 345 minutes left | Size | From published speeds |
| --- | --- | --- |
| 4,600 paths, three numbers a minute | 4.8 million numbers, 19 MB | about 0.05 s |
| one contract on all paths | 1.6 million prices | about 0.06 s at 40 ns a price on one core |
| four charts | 6.4 million | about 0.25 s |
| the whole chain on the lines | 0.2 to 0.3 million | about 0.01 s |
| the whole chain on all paths | 317 million | over 10 s: **not done** |

The speeds are [the reports'](../../../../engine/reports/2026-12-25/what-if-in-production.md#making-full-repricing-fast), not ours. **The budget [p]:** from a new minute to a ready picture with four charts, at most **0.4 s** for 95 of 100 redraws at 09:45, on two threads of the server; at 60 times speed a minute lasts 1 s. Memory: at most 40 MB a session and 15 MB an underlying's table. A session holds one whole picture; of the one its paths are ranked by it keeps the index of the paths, their edges and the past days they are made of, a third of a picture. The picture being drawn belongs to the worker. T22 measures it before any page is built.

**It never falls behind.** The worker always takes the newest minute; minutes that passed while it worked are left out of the pictures and counted. The edges of a left-out minute, which are cheap, are worked out when it is idle, so the trace of 60 minutes ago stays whole; until then the trace has a gap.

**At most two sessions redraw at once [p]**; a third waits its turn and its picture says "waiting".

### Which form the page draws

(The operator, 29 December 2026, ENG-55.) `whole_day` ([above](#paths-that-differ-in-how-lively-their-day-is)), on the replay, on a live day and in `check whatif redraw`: each path follows one past day from its minute to the close, brought to the size expected today. It is the form that stands on the free days; 2024 has not judged it, and the page says so until it has. An answer, a list of what is offered or a kept picture belongs to the rule and the form it was made with, so none of another form's is read.

**With it 2,000 are drawn all day,** and the 5,000 of ENG-51 fall away. There are only as many different lines of the index as past days that hold the minutes left; more paths would draw the same lines again. The count below, with the time left, is that of every form whose paths change their day on the way.

### How many paths

(The operator, 29 December 2026, ENG-51: as many as possible at the start and fewer later, never under 2,000.) `how_many.rs`: 5,000 × the minutes left ÷ 375, by whole hundreds, never under 2,000. So 4,900 at 09:20, 4,600 at 09:45, 4,000 at 10:30, 3,000 at 11:45, and 2,000 from 13:00 on.

**Why with the time left:** what an edge misses by the luck of the draw is the width of the cloud ÷ √(paths), and the width grows with √(minutes left). With paths in step with the minutes that miss is the same number of points all the morning, and smaller from 13:00 on.

**The same dice:** path 17 is path 17 however many are drawn. A picture with 100 paths fewer is the one before without its last hundred, and every path that stays keeps its days. A kept picture keeps its own number, and "of so many paths" on the page is always the picture's own.

**What the tests judge** are 2,000 paths at every start; more of the same paths change what luck does and nothing else. **Gate C is timed with the number the page draws,** which is what `check whatif redraw` takes when it is given no `--paths`; its answer tells the number. If 4,600 do not fit the 0.4 s at 09:45, the 5,000 gives way, not the time. What belongs to a minute and not to a path, the usual smile's change since the start, the root of the time left and the interest, is worked out once a minute; the paths go in blocks of 64, each block through all its minutes, since a path's small moves come from one past day; and a call and a put at one strike share their volatility and the tails of the curve. None of it changes a digit.

## The tasks

### T14: the table of past minutes

`past.rs`, `past_table.rs`, `past_file.rs`, `past_days.rs`; `/app/data/whatif/minutes/<UNDERLYING>/<year>.parquet`, `ssp_schema` 1, one row a trading day and minute, the first at the open with the day's first price: `date`, `minute` (of the day, when the value stands), `expiry`, `days_left`, `spot_paise`, `vix_x100`, and at each 5-minute mark `height_left`, `tilt`, `bend`, `gap` (null where unknown). Written by the `market_scan` job after its candle listing: the days it lacks, a span the scan was asked to read again, or a whole year when its file cannot be read or is of another version, to a `.partial` file and renamed. One file holds one year and the years are read and written one after the other, so an evening writes the running year alone and never holds more than one in memory. `years.json` beside them names the years that a scan has gone through to its end. A folder without it, or with one of its years missing, is not read at all and the years are named, so nothing is ever drawn from the years that happen to be there. A failure here harms no other part of the scan and is told in its summary. It reads the server's own admin rows, so a day before the first `cm` session row is absent and named `no_session`. An earlier release ignores the folder; every file can always be made again. Every command that is given the past's table takes this folder, or one file with all years. In memory it is held once for all sessions as columns of `f32`. NIFTY alone, and its free days alone, until 2024 has been opened for the paths. `check whatif past --candles <dir> --admin <file> --out <dir>` makes the same folder elsewhere, with its counts in `past.json`; T21 needs it.

- **The smile as it stood, not what the rule left over.** The dials after 60 minutes are not those after 5 taken twelve times, so own parts of 5 minutes do not add up to a run, and a play may begin inside one. `height_left` is the height times the root of the time left, the usual move of all that is left; tilt and bend are counted in that move. So no number of the table hangs on the rule or on the clock, and neither ever rewrites it.
- **The gap** is the logarithm of the forward over the index, the middle one of the mark's five minutes. A minute counts if at least 3 strikes have call and put and its forward lies within 3% of the index; a mark needs 3 of its 5. While a settlement is averaged there is none.

Tests: a day added leaves the others' rows and the other years' files; a file that cannot be read is made anew and no other with it; one file with all years reads the same; a folder that lacks a year, or that no scan has gone through, is not read; a day whose chain is refused is absent and named; each number is the measuring's own reading; no locked file is opened; `days_before(D)` never yields D. Control: yield D.

### T15: what is known at a minute

`known.rs`, `played.rs`, `alike.rs`. `Known::at(day, second, before)`, with one reader for a day of candles (`CandleReplayDay`) and one for a per-second day ([the two kinds](#the-two-kinds-of-data)), copies the day's minutes **closed by that second**, the chain of that minute with its smile and its forward's gap, and what stood before the day opened: the evening's index and India VIX, the day's clock. Every later function takes `&Known`, never a day. The past comes as `past.days_before(known.date())`, the rule as `rule.for_day(date)`, whose dials were made only from days before that year.

- **Refused with the reason:** `no_minute` (no minute of the session ends there, or none is left), `no_index`, `no_vix`, `no_chain`, `no_smile` (too few strikes, or a forward that stands more than 3% from the index or rests on fewer than 3 strikes, as in T14), `no_rule` (before 2020), `few_past_days`.
- **Few past days:** fewer than 100 **[p]** with the same time left (0, 1, or 2 days and more), an India VIX known for that minute, and a weight of at least 0.01, a day with the same India VIX weighing 1. So a kind of day that is rare in the first years is refused in them, by name, and is not judged.
- **India VIX before 09:30** is unsteady: until then the evening's stands for it, on both sides, today's evening against each past day's. A past day whose evening is not held is left out for those starts.
- **A per-second day:** an option traded within the minute if its volume grew from the last second of the minute before. Where that minute has no second, nobody knows, and the option counts as not traded.

**The list of strikes** is one for the whole day in a chain file, centred on the day's at-the-money strike. `tools/fyers/chain.py` picks that strike from the day's **first** minute, so the list is known from then on and a start at any later minute may offer it.

**The test that matters:** the same minute of a day, once whole, once with every later minute altered, once with the later minutes missing: `Known`, the 2,000 paths, the edges, the lines and every price are **byte-identical**. The same for later days added to the past, and for a later year added to the rule. The same again for a per-second day, with every later second altered. **A made-up day written both ways,** its seconds ending on its candles' closes, gives the same `Known` and the same paths to the byte; an option quoted but not traded in the minute counts in neither. No later minute is ever asked for: a day that refuses to answer about one is read to the end of the start all the same. (The paths, edges, lines and prices join these tests with their own tasks.) Each refusal by its reason; 99 past days are too few and 100 are enough. Controls: read the day's last India VIX; read a quote as a trade; read one minute more; let an old second stand for a minute without one; take a day of another time left; let the day itself into its past.

**Holes in a running day.** A minute of the index that never came stays unknown and is counted. The jump over a hole, squared, is on average the sum of the squares it stands for, so the size stays right on average and only grows noisier. A day that is looked at is refused with `minutes_missing` once more than a tenth of its minutes, or of its last hour's, are missing: up to there the size stays within about a tenth of itself 9 times in 10, counted on made-up days. A day that is judged is taken as it is, a halt included.

### T16: the dice

`dice.rs`: `day_of(seed, path, run, weights)`. Tests: the shares drawn equal the weights within the error of 200,000 draws; the same call twice is the same; from 10:00 to 10:01 on a made-up day with a steady India VIX at least 95 of 100 paths keep their past day; a day unfit for the run is passed over, and the next choice does not depend on the thread. Control: draw anew from the minute.

### T17: the paths

`paths.rs`: `paths(known, past, rule, dice, variant) -> Paths` (index, height, tilt, all `f32`, a minute a column). Tests: every path starts at the real price; with one past day in the past every path is that day, scaled; a run that crosses a missing minute or mark is not lent; a day on which the index stood still for a quarter of an hour, a halt or a fault, lends no run at all and is named among the days left out, as the clock leaves it out; a fall in the past carries its own rise of volatility, not another day's; across a run's end nothing jumps; a path that remembers is larger after a fall than after a rise, and its past sizes read that day's minutes up to the run's start alone; gap, tilt and bend keep their real spread on a made-up market that comes back; a line in the time of day gives each start its own numbers and a flat one gives them back; numbers made anew each day know the days before alone, and a day with every later day altered keeps them to the last bit; a past day read with the day's own numbers gives itself back; the opening price moves no size. The table of the paths' own c after a hard leg ([days that turn](#days-that-turn)) is read here, before any real day. Controls: take volatility's own part from another day; add gap and tilt run by run.

### T18: the cloud, the edges, the lines and their table

`cloud.rs`, `lines.rs`, `added.rs`. Tests: edges by hand on 40 paths; a made-up cloud with a known middle path; the line nearest an edge is not the one closing 20th when that one wandered; the table's figures by hand, the straddle's strike kept while the index leaves it; ties; the counts add up to 2,000 with those beyond; the bend arrives at the target and leaves the start where it was; a named day after the start is refused. Control: choose by the close.

### T19: prices, settlement, halts, spreads

`price.rs`, `halt.rs`. **A price in the thousands of paths** is made without its Greeks and eight at a time, in safe Rust and without asking for a special processor; it is the one formula written a second time, so a test holds both to each other over the whole range of strikes, times and volatilities, calls and puts, with an interest rate above nothing, and at minutes inside the half hour that settles, where the rest of the strike and the share still open go in. The rule's own prices stay as they are.

**The mean of the paths' prices** needs no addition for the scatter of volatility: every path carries its own part of it, so what the scatter adds to a price is in the mean already.

Tests: at the start every contract's price is the chain's own; a call less a put is the forward less the strike on every path; the forces add up at every minute, by hand on two of them and to ₹0.10 of all orders on made-up days; the last half hour settles on the mean of the path's minutes, by date; a halted path has no price after; a chain on a line keeps its order (a lower call never costs less than a higher one, and no three neighbouring strikes make a butterfly worth less than nothing) or names the strikes that break it; `beyond` is set. Control: price with the start's clock.

### T20: marks B and C, and the timing

**One type, `Way`, for a path and for a real day:** the same columns, a minute each, from the start to the close, and the minute a halt ends it. Every mark asks a `Way`, so a day and a path are never counted by two codes.

`ranges.rs`, and `ssp-app check whatif paths --candles <dir> --admin <file> --past <file> --rule <file> --out <dir> --commit <hash>`, writing `paths.json` with every mark, its count and its band, `paths.txt` with the answer in one line, `free_days.json`, which the opening of 2024 asks for, and for the blind test `blind.json` with its `blind_key.json`; `--days <date,…>` with `--parts` and `--variant` tries a few named free days, says so and writes no answer; `check whatif redraw` prints the redraw's times and memory ([below](#one-day-to-look-at)). Tests: on a made-up market drawn from the tool's own method the marks pass; with its moves made 1.3 times larger B1 and B3 fail, below and above; with only its falls larger the lower edge alone fails; days mixed at random fail B6; a cloud that is too wide fails B5; misses put in a row fail B7; a group is never made from the outcome; a day judged once a mark and a start; the starts are the twelve half hours, eleven on a day that stops at 15:15, and none asks about a time after the close; the later starts change nothing in what decides; a line reached counts by the index's minutes and not by its close alone; of [the first table](#the-two-tables-that-judge) runs drawn at random fail and whole days pass. Controls: judge the edges both sides together; read the table without the joins.

#### One day to look at

ENG-46, the operator, 26 December 2026: the code of these tasks may be built before gate A, so that one live day can be looked at. No test, no page and no gate falls away for it, and everything it writes begins with "not tested yet", with the form it was drawn with and what is not in it yet.

`ssp-app check whatif redraw --day D --minutes 09:46,14:00 --past <file> --rule <file> --candles <dir> --admin <file> --out <dir> --commit <hash> [--archive <dir>] [--recent <dir>] [--paths 2000] [--seed 1] [--threads n]` draws one day at the minutes named and writes, for each, a report and a page of text: the edges and the middle at every minute, the three lines with their table and the straddle along them, and six options, the two at the money and the ones 1 and 2% out on either side, with their edges, their mean and their price on the three lines. A minute that cannot be drawn is named with its reason. It prints how long the paths and the prices took, and the memory.

- **The day** comes from the minute candles, or with `--archive` from the per-second files; both say the same of a minute ([T15](#t15-what-is-known-at-a-minute)).
- **`--recent`** holds the index and India VIX of the days just before, laid out like the candles, for the evening's two closes and the week the size asks for; without it they come from `--candles`.
- **The last evening may come from the recorder** (T80), on the page alone: where the candles of the day before the start are not there yet, or not whole, its index and India VIX are read by the minute from the recorder's own day, with the high, the low and the close for its pivots. A day of which a minute is missing has no pivots, since its highest and lowest are not known; where neither the candles nor the recorder can be read, both reasons are told. Whole candles win as soon as they are there, no earlier day is read so, no option of that day is opened, and the start says it (`recorded_evening`). Without it a live morning waited for the night's download.
- **What may be opened stands in the code** (`looking.rs`), not in a flag: every free day, each day after 24 December 2026 among them; beside them 27 October and 22 December 2026, to look at and never to judge by; and of 18 to 24 December 2026 the index and India VIX alone, no option.
- **What came** is read for the report after the picture is drawn, never before.

`picture.rs`, `picture_report.rs`, `picture_text.rs`, `looking.rs`. Tests: a day by the second and the same by the minute give the same; every shut day but the named ones is refused, and of the week before the index alone is lent; the evening's closes and the week are the files' own; a day without its evening, a shut day or no minute to draw writes nothing; the three lines are the same paths in every chart; one thread and three write the same bytes.

**Shown beside the marks, judging nothing:**

- **How often a line is reached** by the close: yesterday's high, low and close, the pivot and its three lines on either side (as on [the page](page.md#t55-the-pivot-levels-as-marks)), and as many places that are no level at all, at like distances in usual moves. For each the days on which it was reached against the sum of the paths' shares, and the same by tenths of the share. It reads the paths' highs and lows, which the marks at fixed times do not: on made-up markets a right tool passes in 97 of 100, paths 15% too wide or too narrow fail.
- **Marks A2 and A3 of the rule once more** with volatility's own scatter ([T10](measure.md#the-definitions)) put on. The rule aims at the middle price and those marks add prices up, so a part of what they show as too low can be the way of counting. Nothing is fitted to it.

### T21 (local): gate B

The ten variants on the free days, with the table that judges them; the chosen one with every mark; the calm group's two edges in a table of their own; the twelve starts beside each other; the mornings after a large gap in a table of their own, by India VIX of the evening before, up and down apart; then 2024. The report names the groups that are trusted and those that are not; the list goes into the installed rule (`rule.json`, `trusted`), off the repository like the rest of it, and the page reads it.

### T22 (local): gate C

`check whatif redraw` on the server for three days (0, 1 and 2 days left), at 09:45 and 14:00, with 1, 4 and 8 charts, alone and beside a running backtest. The report gives the slowest of 200 redraws and the 95th of 100.

### T23: the what-if inside the replay session

`ssp-app/src/replay/whatif/`. A replay without a strategy, of a candle day or of a per-second day, may carry a what-if. **The replay's own thread makes `Known`** at each new minute and hands only that to the what-if's worker, through a place that holds one: a newer minute takes the older one's place. The worker never holds the day. A seek back forgets the pictures after that second; the same dice give the same pictures again. A strategy attached, orders placed or a locked day: refused. The session's end, its idle limit and its place among the user's replays are the replay's.

`state` events gain `what_if`: `null`, or `{"version","minute_ts","left_out","waiting","refused","near"}`. `near` is `null` on a candle day; on a per-second day it is `{"ts","below","path"}`, how many paths lie below the real price at that second and the number of the nearest, against the newest picture.

Tests (`tests/integration/app/`): playing at 60 times, the pictures' minutes only rise and the last is the day's last; `left_out` counts; seeking back and playing again gives the same bytes; closing the replay ends the worker; the whole day altered after the minute changes no answer (the guard again, through HTTP); a per-second day draws once a minute while `near` follows each second, and `near` changes no picture. Control: hand the worker the day.

### T24: the routes

| Method and path | Request | Response |
| --- | --- | --- |
| `GET /api/v1/what-if/offer` | `?underlying=NIFTY` | the first day a start may have, the days held as candles and those held by the second, each reason a day is refused (`locked` among them); the rule: version, dials with ranges and days; the groups that are trusted; the named days; the spreads' cells with their days; T25's count |
| `PUT /api/v1/replays/{id}/what-if` | `{"seed"?: 0 to 4294967295, "line"?: null \| {"kind":"ordinary","which"} \| {"kind":"target","level_paise","at_ts"} \| {"kind":"move","percent"} \| {"kind":"day","date","sized","gap"}}` | `200` the setting with its seed (drawn once when absent), the group of India VIX and whether it is trusted, on how many past days it rests, the day's events; `422 what_if_refused` with the reason; `409` with a strategy or orders |
| `DELETE /api/v1/replays/{id}/what-if` | | `204` |
| `GET /api/v1/replays/{id}/what-if/picture` | `?of=spot,atm_straddle,pe:2500000` (at most 8 **[p]**) | for each: `minutes`, `edges`, `middle`, `lines` (lower, normal, upper, added), each with its row of the table, `grid` (`from`, `step`, `counts`), `beyond_paise`; once for all: `version`, `minute_ts`, `first` (the first picture's edges), `ago` (the edges of each past minute as drawn 60 minutes before), `halted` |
| `GET /api/v1/replays/{id}/what-if/real` | `?of=atm_straddle` or `atm_iv` | the real day's side of that chart, each minute at the strike nearest to the options' forward |
| `GET /api/v1/replays/{id}/what-if/chain` | `?line=normal&ts&spread=1` | the chain on a line at a minute, each price with its price at the start, IV in the app's yearly figure, `beyond` |
| `GET /api/v1/replays/{id}/what-if/reading` | `?line=normal&ts&contract=pe:2500000` | the smile at the start and there, why the price moved, priced in against what came, the table |

`line=real` answers `chain` and `reading` for the real day up to the replay's second. The page fetches `picture` when `state` brings a new `version`, one request for the charts in view, or two where more than 8 are, never two versions beside each other, as the chain panel follows `chain_version`. Answers are compressed. An unknown value is `null` with its reason. **A link holds the seed and the rule's version;** opened under another version it says so and draws anew.

Documents: [http-api](../../http-api.md) §7, [data-model](../../data-model.md) §3, [architecture](../../architecture.md) §2.

Tests: every success and refusal; another user's replay is `404`; no more than the limits; the sizes of the answers at 09:45.

### T25: checked against each new day by itself

After a new candle day enters the past, `market_scan` works out for it, from 09:45 and from every half hour after it to 15:15, one row a start: marks A's three errors, and whether the real level stood inside the ranges and each edge at 15 minutes, 60 minutes and the close, as far as they lie before it. Kept in `/app/data/whatif/watch/<UNDERLYING>.parquet`, from 1 September 2026 on, all of it from the minute candles. The days up to 24 December 2026 come in only when their opening for the paths, after gate B, is recorded (`paths_since_sep_2026`); a day after it has no lock and comes in at once. The days that were read while the engine was built never do. `offer` gives the counts of 09:45 and, apart, of each start; the page shows them, and nothing is tuned on them.

`watch.rs`, `watch_file.rs` in the engine, `jobs/watched_days.rs` in the app; `ssp_schema` 1, one row a day, start and version.

- **The picture is the page's own:** the same rule, form, number of paths and dice as the running day's board has at that minute (`dice_at`, `seed_of_day`), and the past days as the running server holds them.
- **The version** is the fingerprint of the rule's file, the name of the paths' form and the number of the way the dice are thrown. Another version begins its own count; the older rows stay.
- **A row** says besides: the days left, who made the candles, the fingerprint of the chain's file, and why a start has no picture, as `minutes_missing`; such a start is counted nowhere. The errors are means in rupees over the options up to 3% away, beside the two simple rules, and stay empty where the option has settled.
- **A day is counted once.** Where its file was written again later, the row stays, and the scan's answer names the day (`written_again`). A day that cannot be started as a whole, a torn file or an evening that is not held, is `left_out` with its reason, and the next scan tries it again.
- One thread, after the past's minutes, and it stops with the scan; each finished day is written at once. A file that cannot be read is left as it is, and said.

`offer`'s `watch`: `since`, the first day counted under this version; `days` and `closed_outside` for the close from 09:45, as before; `starts`, by the clock, for each end how many days, how many within the middle 90 and 50 of 100, and how many beyond each edge.

Tests: a day is counted once a start; a changed rule starts a new count under its version; the errors are those of the measuring code; a locked day's file is never read; a torn chain is left out and comes in when it is whole; a scan that stops adds nothing. Control: the lock left out.

### The straddle's band, day by day

Decided by the operator on 31 December 2026 (UI-45): one line on the page that warns when the straddle's band has missed too often lately. The page told every day the same, however its prices had done lately. The count is made first and the line after it.

**The count** (`straddle_band.rs`, `band_file.rs`): one a day, on days with 0 or 1 day left.

- **From 09:45 alone,** for the starts of one day hang together. The straddle at the money at that minute, its strike held; its real price at 10:45, both legs traded in that very minute; and whether that lies inside the band of 90 of 100 paths told at 09:45. It is where [T20](#t20-marks-b-and-c-and-the-timing)'s test of the prices puts the straddle after 60 minutes, to the last path.
- **The picture is the page's own,** as for T25, and so are its days, its version and its lock: `market_scan` writes `/app/data/whatif/straddle/<UNDERLYING>.parquet`, `ssp_schema` 1, one row a day and version: the days left, who made the candles, the fingerprint of the chain's file, how many paths lay below the real price and how many there were. It is a file of its own, so an older release goes on reading and writing `whatif/watch/`, and a day that such a release counted gets its straddle at the next scan.
- **A day without the straddle at the start or without its price an hour later is counted nowhere,** nor one with more days left; its row says why (`refused`).

**The line** stands when 13 or fewer of the last 20 counted days lie inside, and only on a day that has 0 or 1 day left itself. It reads the days before the one on the screen, in a replay too. With fewer than 20 counted there is no line. A right band lies inside on 18 of 20, so by luck alone the line comes in about 4 of 100 years **[p]**. **Nothing is tuned on the count,** and no price, path or band changes by it. 13 and 20 are not moved to make the line fit.

**The same count on open days:** the part `straddle_band` of `check whatif paths`, which is run only when it is named. A locked day is refused as everywhere. It tells each day with the 20 before it and whether the line would have stood, all days as one season, and each year by itself with 20 days of its own. What the line has to do there was written down before the count was read.

Tests: the count is that of the prices' test, on both kinds of day; a row is the picture's own, reckoned a second time; a leg missing at 10:45 leaves the day out and one missing a minute beside it does not; the band's edges; 13 and 14 of 20, 19 days, and an old miss that has dropped out; another version begins at nothing; a day is counted once, a file an older release wrote goes on, and a torn file is left as it is. Controls: the day itself among its 20, the ends of the hour moved by a minute.

### T34: over the nights

Paths go on after the close to the expiry: a night's gap from past nights of the same kind (ordinary, weekend, holiday: a weekend's gap is 1.4 times an ordinary night's), scaled by India VIX, the height moved by the night's dial and its own part from the same past night; then the next day's runs. The chain reopens at 09:20, the first five minutes not priced. The page gains an end: this close, or the expiry. Marks B and C at the next day's 09:45 and close, over the days with 1 day left; the local session runs them, and it goes live only if they pass. An event is in the day, not in the night before: the nights before nine Budget days and 23 RBI days were ordinary. If the smile's bend grows with the day ([T52](measure.md#the-bend-grows-as-the-time-left-runs-out)), a drawn line steps down at the open, where that growth is dropped at once: how far the bend really falls over a night is this task's to find, with a form of its own.

**In three steps, each only when the one before it holds:** the index, then volatility, then the prices. Nothing of a night is on the page before the last.

**The index over a night.** `paths/over_night.rs`, `nights_seen.rs`, `nights_report.rs`; the part `nights` of `check whatif paths`, which is never run unless it is named. On days with a day left or more, from 09:45:

- **A night** goes from the last value of the index to 09:20 of the next session. The first five minutes belong to it, for no option is priced before.
- **A path goes on** from its own close. It takes one past night of the same kind, by the weight of India VIX, that night's move divided by the India VIX of its evening and brought to the path's own. A kind with fewer than 100 past nights borrows those of the weekends, brought to its own size, and is counted by itself.
- **India VIX after the night** is the path's own at its close, as every picture before 09:30 reads the evening's. What the night did to it comes along with the first run of the next day.
- **The next day** is made as today is, in the same form, by what is known today alone; its size begins with the path's own today as yesterday, and with no move of the morning, for the path knows none.

Three forms, no fourth, and they add no number:

| Form | The night | The next day |
| --- | --- | --- |
| `night_plain` | any of its kind | as today's |
| `night_like` | those whose day was like the path's: how large it was for India VIX, its last hour, and where that went, by the widths of [a like day](#paths-that-differ-in-how-lively-their-day-is) | as today's |
| `night_kept` | as `night_like` | the one that really followed that night |

**Marks, written before anything is run.** At 09:20, 09:45 and the close of the next day, counted from the start: B1, B2 and B3 as they are, by the limits they have. The night alone, from the path's close to 09:20: B1 and B2 for each kind of night, which is its spread, counted in days.

**The choice, on 2020 to 2022, by five draws, the first of which judges:** a form comes into question if B3 holds at all three ends and the night alone holds for every kind. Of those the simplest is taken. Another takes its place only if its miss at the next close is smaller in every one of the five draws. Then the chosen form is judged on all open days, with the later years shown apart.

**Both days must be open:** a night is lent, and judged, only if the table of past days holds its evening and its morning, and that table holds no locked day.

Shown beside, and judging nothing: the miss of a bell at India VIX and the clock, and of past days unscaled; how many past nights there are of each kind, the largest of them, and how many real nights lay beyond it; falls and rises apart; how far the kept India VIX stands from the real one at 09:30.

Tests: a past night by hand, with its kind; a kind with few nights by hand; every path opens where its night puts it; a kept night goes on with its own next day; where wide nights follow lively days, only the nights of like days know it; a changed rest of today and a changed tomorrow change nothing; a night wider than all before it lies outside every path. Controls: the India VIX of the start in place of the path's own; the next day read from the table.

**The form that stands since 29 December 2026: `night_like`.**

**Volatility over a night.** `paths/night_smiles.rs`, `night_heights.rs`, `night_heights_report.rs`, in the same part `nights`; under `height_at_the_money` in its report. Asked is how the smile's height at the money changes from the evening's last minute to 09:20 and to 09:45, the same expiry at both ends, by today's clock throughout, on the index of `night_like`, which stays to the last bit. Three forms, no fourth, and no number is chosen for them:

| Form | What the rule says | What is lent on top |
| --- | --- | --- |
| `height_as_by_day` | its answer to the night's move and its drift, as by day over its longest time ahead, the night by its weight in the clock | what it left over on a past night with the same time left, by the weight of India VIX |
| `height_of_the_night` | its drift alone, and an answer of the night's own: one number for falls and one for rises, all kinds of night together, the move counted in usual nights of its kind; made for each year from the years before it by least squares, from 10 nights a side | the same |
| `height_of_a_like_night` | as `height_of_the_night` | what was left over on a past night with the same time left **whose index moved like the path's**: both moves in usual nights, held within 3, by the width 0.5 that the net move has in [a like day](#paths-that-differ-in-how-lively-their-day-is) |

- **Why not the very night that lent the index:** that is any night of its kind. After an expiry it has no smile of one expiry at both ends, and most others have another time left. If only nights with a smile lent, the index would change. The like move keeps the tie between the two.
- **From 09:20 to 09:45** all three go on as by day: the rule along the path's own index, and the own part of the past morning that lends the next day's smile.
- **A night with fewer than 100 past nights to draw from is left out** by its name. How many there were, the middle and the least, and how many nights of 2020 to 2022 fall out for it stand in the report; if that is more than a tenth of them it is said beside the result, and the 100 stay.

**Marks, written before anything is run.** A night is ranked among those of its paths **whose index stands on the same side** as the real one: where volatility rises when the index falls, a real fall stands high among all paths even under a right rule. For 09:20 and for 09:45: falls and rises together B1 and B2 by the limits they have; falls and rises each by themselves B1, B2 and the mean rank, each inside what luck allows 999 times in 1,000. That is 16 marks, and a form comes into question if it holds them all. On made-up nights (29 December 2026), some 430 of them as from 2020 to 2022, a right rule holds all 16 in 92 of 100, one 15 in 100 too narrow in 10, too wide in 3, one that leans by 0.3 of its width in 1, one that leans one way for falls and the other for rises in 1. On as many nights as there are open days a right rule holds them in 98, the wrong ones in 0 to 2. With B2 by its limit of the day on each side alone, as first planned, a right rule would have held in only 55.

**The choice** is made as for the index: on 2020 to 2022, by five draws, the first of which judges; the simplest form that holds; another only if its miss at 09:20 is smaller in every draw, **with the index as it went,** so that the miss asks what a form knows of volatility and not of the index. Then once on all open days, the later years apart. Mornings of an expiry day are counted by themselves and judge nothing.

**Run on the nights of the open days on 29 December 2026: not passed.** `height_as_by_day` was chosen on 2020 to 2022 and does not hold all 16 marks on all open days. The marks stay and no further form is tried on these nights. So a night shows the index and no prices, and what follows below on prices over a night is not run until a form of volatility stands.

Tests: the night's own numbers come back from the years before, falls and rises apart, and the year itself changes nothing; a night without a smile at either end lends none; what is left over goes with the path's own move only where a like night lends it; as by day the night's own numbers are not asked; the morning goes on as a past one did; a real change stands among the paths on its own side alone; the 16 marks, the choice and the mean rank by hand. Controls: all paths in place of those on the day's side; the year itself counted in the night's own numbers; a like night drawn without its move.

**Open, and to be fixed here before the prices over a night are judged:**

- **What is told for an option at 09:20** is the mean of its prices over the paths, with the index as it went: the form of volatility that stands, on each path what it was lent, and the evening's smile at the same distances in usual moves. Its bend grows by (time left in the evening ÷ time left at 09:20)^n. **The night's number n** is searched from −3 to 2 in steps of 0.1 and made for each year from the years before it: the one with which nothing is missed in the mean further out.
- **Why the mean over the paths and not the rule's one price:** volatility that scatters lifts the mean price of a far option. On made-up nights a right rule without the scatter came out 8 to 9 in 100 of time's part too low further out, with it at nothing.
- **The night's rival has a time dial of its own,** as today's rule has by day; without one a form of the bend would win against a straw man. It has the same volatility at the money and the same scatter, and is made from the same years.
- **A mark by the mean:** single predictions over a night are too noisy to show a right form; on made-up nights it met "a tenth less" in none of 60 histories. So the average of the next morning judges, by [the part "the night"](measure.md#t40-what-time-alone-takes) of what time alone takes and by its limits: near the money calls and puts each by themselves, further out both together; and single predictions may not get worse than the rival's, by at most 0.5% near the money and 2% further out in 95 of 100 redraws. It goes to the operator as a question of its own, and nothing is run before the answer. If it fails, a night shows the index and no prices.
- **How often it tells right from wrong,** on made-up nights (29 December 2026), 230 of them with one day left: a right rule holds the mean in 94 of 100. One whose volatility is 4 in 100 off, whose smile does not grow or grows twice as fast never does; 2 in 100 too high never, too low in 31. With calls and puts apart further out as well, a right rule would hold in 37: too few nights. A rule that leaves out the night's answer to its move is not seen here, since falls and rises even out; the marks of volatility over a night see it. For the same reason all open nights with one day left judge it, once, and not 2020 to 2022 first, where it would hold in 7.
- **Shown:** how far the height at the money changes from one session to the next, by days left, on the paths against real days.
- **A night larger than all before it** lies outside every cloud made of past nights. The page says from how many nights the picture is drawn and how large the largest of them was, counted when it is drawn, and that no night among them was as large, where that is so.
- **To be collected first:** the days on which the heaviest shares report their results. They are known beforehand and touch the night, not the day.

### T41: the Greeks by a real step

Near the expiry a Greek taken as a slope misleads: delta changes within a few points. So each is what a real step does, priced again by the rule, in rupees and for a lot: **one strike up and one strike down** (50 points in NIFTY, 100 in SENSEX), each with its own dial; **one more hour**, or until the settlement if less is left; **one point more of the yearly volatility** the option chain shows. Whether that last step becomes **a usual change of volatility** until the chosen minute, beside **a usual move of the index** in the same time, both read from the paths, goes to the operator with the page's design: a point is much with a month left and nothing with an hour left. Beside them stand delta, gamma, theta and vega under their own names, by Black, as the chain shows them.

- **Two deltas:** with the strike's volatility held, and with the smile moving as we measured. The second is shown only after gate A.
- **Theta is for the next hour on our clock,** never "a day", which means nothing with three hours left. The replay and the Simulator count by the wall clock, so theirs differs, and the page says so. `greeks.rs` is not touched.
- **The move that makes good what time takes** by a minute u: how far the index must go, up and down, for the contract to be worth at u what it is worth now. It uses the rule with both its dials, since the index moves in it.

Tests: in the settlement half hour, with half of the window gone, delta and gamma are what a hand calculation gives; the step up and the step down differ as gamma says; a call has no move down that makes it good; the move found, priced again, gives back the price. Control: one dial for both sides.

### T43: the peak, and what it takes now

`peak.rs`, for a contract and a minute, from what is known at that minute:

- **The peak:** the highest price at the end of a minute **since the last fast move began,** its minute and the index then. A fast move is [measure.md](measure.md#after-a-fast-move)'s: 0.75% within 60 minutes, falls for a put, rises for a call, either for the at-the-money straddle. Without one there is no peak: the day's highest price of an option near the money is often its first minutes, when time value is largest, and says nothing about a move.
- **What it takes now:** the index level at which the contract would be worth its peak again at this minute, by the rule with its dials for falls and rises, for as many minutes as have gone by since the peak, at most 120. A fall lifts volatility, so the put needs a little less than time alone would ask; a rise lowers it, so the call needs a little more. Beyond 3% from the index, where the rule was never measured, there is no level but the words "further than 3%".
- **Where the premium went:** the loss since the peak in rupees, in three parts that add up exactly: the index, the time, the contract's own volatility (volatility, smile and gap together). Each is the difference of two readings of [the forces](#the-forces-in-rupees), so the page never names two figures for time.
- **Reached again** means that the price at the end of a minute is at or above the peak. A tick inside a minute does not count, since nobody can count on filling there.

It needs no path and no chance. The answers of T24 carry it for each contract asked for.

**Settled while building it:** a second fast move has begun when the close it is counted from lies after the furthest point of the one before and a third of that one had been given back by then (the third by which [T45](#t45-how-often-the-peak-comes-back) knows a way back). So a second fall that goes deeper than the first counts, and a long fall that goes on stays one move. For the straddle the later of the two ways counts, and the level is looked for on that side. The one step of the forces, five parts in one order and in the reverse one, is `forces.rs`; whatever tells a force in rupees sums it.

Tests: an example by hand, 25,000 to 24,700, with its three parts; the level found, priced again, gives back the peak; with volatility held a put after a fall needs more and a call after a rise less; prices and index after the minute replaced by nonsense change nothing; a day without a fast move has no peak; a second fast move starts a new one; a price inside a minute above the peak changes nothing. Control: the peak since the open.

### What an option is worth by time and level

Asked for by the operator on 30 December 2026 (UI-42): a table that anybody can set as he likes, tied to the market, of what an option or a straddle is worth if the index stands at a level at a time. It is the price rule and nothing else: no path, no chance, no advice.

- **A cell** (`here.rs`, `grid.rs`) is the price rule asked for one place: the index there, the minutes until then, the way it went. To the last bit it is what `steps.rs` says of the same step. Its three parts, the index's way, time and volatility, are [the forces](#the-forces-in-rupees) between now and then and add up to what changed.
- **The row of now** asks the rule for 15 minutes, its cells and the level that a price needs alike: an index that is suddenly 1% away has not got there within a minute, and nobody measured one that had. It hangs neither on the price that somebody looks for nor on how long ago it was seen, so what an option is worth now never changes with a wish; and from this row to the next, a quarter of an hour later, only time passes. The cases of the mark below count the minutes since the price was seen, as they were written.
- **The settlement** needs no rule: the columns mean the average of the last 30 minutes, the cells are what the option pays.
- **The level a price needs** (`needed.rs`) is the search of [T43](#t43-the-peak-and-what-it-takes-now), moved out of it so that there is one and not two. A single option is searched from 3% on one side to 3% on the other, since a price below today's lies on the far side of the index; a straddle outward from its strike, each way by itself, and one that is worth more than the price at its strike says "at every level".
- **Typed figures** (`typed.rs`). A price: the factor on the whole smile at which the option costs it, so both legs of a straddle and every other strike keep their proportion. A level and a time: the smile is carried there by the rule, point by point, so that every option begins at the price that the cell of that place tells; with a price typed beside them the rule isn't asked and they may lie anywhere on the day. A volatility: from today's to the typed one along the market's clock, then level, the smile keeping its shape and riding with the index.
- **The price to look for** (`highest.rs`) is the highest at the end of a minute after 9:30, for the straddle the sum of the two within one minute. A higher one of the first quarter is named beside it and never taken by itself.

**The mark for the needed level,** written before any figure was counted. It is asked nine questions: the put after a fall, the call after a rise and the straddle at the money, each with 0, 1 and 2 to 5 days left; each at 60 and at 120 minutes, for the straddle below and above by themselves. No case has a wanted price from before 9:30, none is asked before 9:45. For each question the level that the rule names is held against the one at which the option really had its price again:

1. it comes nearer than the level "at once" does, in 95 of 100 redraws of whole days;
2. it leans to no side: as often too far as too near, within the band that the number of days allows;
3. its middle miss is at most 15 of 100 of the points that were needed, or 10 points;
4. the second also where the index came within 50 points of the level;
5. it is better in every year but one;
6. the same by the weight of the days; where that disagrees, the level stays shut until the operator has seen both.

A question with fewer than 30 days stays shut. One that fails shows words in place of the number, and no range is shown. `check whatif levels --cases <file>` answers a file of cases: a day, a minute, an option, a wanted price, the minute it was seen, and where wished the levels that came after 30, 60 and 120 minutes. It writes the levels that the rule names at once and after those minutes, and what the rule says the option is worth at the levels that came. It begins where the table of that minute does: at the trades of the minute itself, and by the rule where one is missing or none can be right. Until 31 December 2026 it began at our smile's price of the option; the start was changed before any figure was counted, and the six marks and the cases stand as they were. It opens no locked day and reads nothing after the minute of the case. **It counts nothing itself:** whoever made the cases holds the answers against the real prices and writes what passed into `levels.json` beside the rule's file (`level_marks.rs`), with the hash of that file and no figure. Until then every level is "not judged yet".

Tests: a cell is the rule's price to the last bit, a straddle's the sum of its two; the parts add up; a call's cells rise from left to right and a put's fall; near the strike a later row is worth less; the needed level, priced again, gives the wanted price, at this minute it is T43's; the cells of now are the same whatever price is looked for; today's price typed changes nothing; a level and a time typed begin at the cell of that place; prices after the minute are never read; a shut day of the cases is not opened; a mark for another file of the rule tells nothing. Control: the minutes since the price left out, the smile not carried, one limit after the other taken away.

### T45: how often the peak comes back

For each contract with a peak, the share of the 2,000 paths on which the price at the end of a minute reaches it again before the close, and the minute by which half of those have. Every path carries its prices already (T19), so it is one comparison more.

**Its own check, before any percentage is shown:** the part `peaks` of `check whatif paths`.

- **Start:** on every free day with 0 or 1 day left, the first minute at which a fast move has given back a third of itself. That is known at that minute.
- **One question a day,** of the first fast move, down or up, that has given back a third, from 09:45 on; on an expiry day before 15:00, and never in the last quarter of an hour. For a near and for a far option (0.5% and 2% from the index at the move's furthest point, proposed): was its peak reached again by the close? Judged are puts after falls and calls after rises; the other two are shown.
- **Four counts judge:** puts after falls and calls after rises, near and far. The number of days on which the peak came back must lie within what a tool whose shares are right would meet in **98 of 100** tries, worked out from the shares themselves. Decided by the operator on 26 December 2026, before any real day was asked (ENG-36).
- **What that tells,** tried on 3,000 made-up fast days, 93 falls and 106 rises a history, as many as give back a third in time: a right tool passes all four in 95 of 100. One whose days are really 35% wilder than its paths passes in 2, really 20% calmer in 21, 20% wilder in 33, and one that lets the shock fade although it stays in 42. So it catches a tool that is clearly wrong and not one that is a little off. Limits tight enough to catch more would fail a right tool too often.
- **Shown beside it:** the days in three equal groups by the share the paths gave, each with its count. As judges they catch less at the same price for a right tool.

Until it has passed, the page shows no such percentage (line 13 of [the plan](README.md#what-is-decided)).

Tests: on paths made by hand the share and the minute are right; a path that touches the peak inside a minute only does not count; the start of the check does not move when the rest of the day is replaced; a market drawn from the tool's own paths passes and one whose paths come back twice as often fails. Control: start at the furthest point.

### T57: days that turn

`turns.rs`, asked by `check whatif paths` with the other marks, written into `paths.json` under `turns`. Built with T20, run with T21. [What counts, and both marks](#days-that-turn).

Tests: a day drawn by hand has its leg, its way back and its minutes; a rise is the mirror of a fall; a fall that is taken back before a larger one that is not is no turn; what lies before the start changes nothing; the same day counts the same read as a path; a market drawn from the tool's own paths passes both marks; paths that turn half as often as the days fail B10; paths whose volatility strays half as far after a low fail B11 and close the premiums alone, not the gate; a day cooler after falls and warmer after rises is not evened out; the low of an expiry day at 14:00 is not asked; fewer than 100 such paths are counted and not judged; the rank with 100 paths by hand. Controls: judge falls and rises together; take the plain quantile; let the leg begin at the open.

### T64: the paths ranked by how close the market runs to them

The operator, 27 December 2026: "the likeliness of the path the market is taking. Rank them with colors and scores with 1-100"; and of the test, "the final test for this will be with the locked days and we will check what those likeliness could mean" (UI-35). The page's half is E34:65.

**One picture is kept,** the one of the minute the reader chose, and held against every minute since; the cloud goes on being drawn anew beside it. A new choice of the minute keeps a new picture.

The operator, 27 December 2026, on the score: "discuss … how to score them as well to try to get a good value". So there are three forms, written down before a real day is read, and no fourth:

| Form | What it holds against the market |
|---|---|
| A, `place` | where the path stood |
| B, `place_and_size` | that, and how large its moves have been |
| C, `place_size_and_vix` | that, and how far India VIX has changed since the start |

- **The place.** At a minute, the path's level less the real index's, over half the width between the kept picture's edges at that minute; before the fifth minute the fifth one's width stands, and where an edge is unknown the last known width. So far: the mean of the squares, a minute weighing half of one 30 minutes later **[p]**. A minute without the index is passed over. A path that ended before this minute has none and stands last.
- **The size.** The logarithm of the root of the summed squares of the one-minute moves, the path's less the market's, over half the width between the 1% edges of the 2,000 paths' own. It counts only since the path's present run began, for with a new past day the old size says nothing, and only once that run is 30 minutes old **[p]**. One-minute moves, because two hours hold 24 moves of five minutes, whose size is one seventh plain luck.
- **India VIX.** The logarithm of its change since the start, the path's less the market's, over the same kind of half width.
- **The distance** is the root of the mean of the squares of the parts that are known, so one scale serves every form and nothing jumps when a part comes in.
- **The score** is 100 · exp(−10 · distance²), rounded, at least 1 **[p]**: 90 at a tenth of the half width, 67 at two tenths, 41 at three, 8 at half. On made-up markets the closest of 2,000 scores 55 to 95 by the hour and a path by chance 5 to 30. It says how well the path has fitted so far. It is no place among the others, no per cent and no chance.
- **The ten closest,** in the order of their distances. Before 15 minutes have passed there are none, `too_early`. Where the closest scores 55 or less the answer says `no_path_is_near`: the market runs like none of them.

**What it may claim.** The ten closest stand where the market stands now, and ten drawn by chance from the kept picture do not, so on any market, even one without memory, the ten miss less for their place alone. Two rivals are fair:

- (a) the ten of the kept picture that merely stand nearest at this minute, whatever they did before;
- (b) ten drawn by chance from the picture drawn anew at this minute.

**The test, its marks fixed before a real day is read:**

- **The form is chosen on the free days up to the end of 2022,** by the smallest miss of its ten; forms less than half of one in 100 apart are alike, and then the simplest stands. That one form is judged once on the free days of 2023, 2025 and 2026, and after that on the locked days. If it fails, no other is tried.
- **What is judged is the moves from the reading on,** so the ten, and those of (a), are first set on the present price. As they stand they lie about a tenth of a half width beside it, and miss some 5 in 100 more for that alone, whatever they know. So if the test is passed the page may speak of the moves from here on, not of the lines' levels.
- **The moves are those the page draws,** since 29 December 2026: the rest of each path made anew at the reading, for the ten and for those of (a) alike. The marks below stand unchanged. The same with the moves as the kept path was drawn, which is what was judged before, stands beside them in the report and judges nothing.
- **A past day counts once,** since 29 December 2026, as on the page: of the paths that began with the same past day the closest alone is one of the ten, and of those of (a). Paths of a form that keeps one past day for the whole day are otherwise one line several times. The 2,000 weighed by their score stay as they were.
- The picture of 09:45 is kept and read once a day, at 11:45.
- A set of ten is scored as a set, at every 15 minutes from there to the close: the mean of how far each stands from the index, less half of the mean of how far they stand from each other (the fair CRPS), in the usual move from 11:45 to that minute; then the mean over the minutes. The plain miss would only prefer calm paths.
- For (b) the mean over many draws of ten stands, so no luck of one draw decides.
- **The word "likely" may stand only if** the ten miss at least 2 in 100 less than (a) and at least 2 in 100 less than (b) **[p]**, each in 95 of 100 redraws of whole days. Until then, and if it fails, the page says "closest so far".
- Then once on the locked days, in the paths' own openings, by the same marks.
- **Shown beside, judging nothing:** the same at 10:45, 12:45 and 13:45; by India VIX and by days left; the ten as they stand, unmoved; the 2,000 weighed by their score and set on the present price, beside the fresh picture; and what a score was worth: by its height, how far the path stood from the index 15 and 60 minutes later and at the close.

**Set on the present price, E34:81.** On the page the rest of each of the ten is made anew at the picture's minute, by the machinery of the fresh picture and with the past days the kept path is made of, run by run (`onward` in `paths.rs`). The level, the volatility, the gap to the forward and the time left then begin where the market stands, in the straddle and every option too. What is ranked stays the path as it was drawn. Of paths that began with the same past day the closest alone is listed. Tests: from the minute it was drawn at a path comes back to the last bit; at every later minute the first value of each line is the picture's own start, in the index and in each option asked. Control: draw the kept path on as it stands.

`ranked.rs`; the count in the command of T20, from the same pictures. Tests: a path the market takes is first with 100; each part of the distance by hand, with its weights, the first five minutes and the age of the run; the score by hand; a missing minute, the first quarter of an hour, a halted path; on made-up days without memory neither rival is beaten, and on made-up days whose paths keep a drift of their own both are. Control: rank by the minute after the reading.

### Which path stays close, and what the stacks say

The operator, 29 December 2026: how many paths stay close to the market all day, and does the side that most of the closest paths take say anything. E34:85. Written down before any of it was counted on a real day; the count of T64 on the free days came before it, so these are not the first look at the ten. `stays.rs`, `stacks.rs`, `by_week.rs`.

**One way to rank here,** the page's own: the average distance between a path and the index over every minute since the picture was made. Of the paths that began with the same past day the closest alone counts, or five of them would be one voice. Distances and moves are counted in the usual move of the span by the day's India VIX, so a wild year does not outweigh a calm one. Whole weeks are drawn again 2,000 times, and "98 of 100" is a share of those.

**1. Is one always close, and closer than luck finds one?** Pictures frozen at 09:20, 09:45, 10:30, 11:45, 13:00 and 14:00, and of each the one path of all that lies closest over the whole rest of the day. Beside it the closest of as many paths of a bell curve with the same size, spread over the minutes by our own clock. Beside that, judging nothing, the closest of a bell with only as many paths as ours hold different past days: paths of one past day are one line several times. **Mark, at 09:45:** ours lies closer on average, in 98 of 100 redraws. Without it the answer is: one is always close, and a coin finds one as close. *Shown:* its average and its largest distance; whether its highest and its lowest point lie within a quarter of a usual move of the market's; at how many of the later minutes it stood among the ten closest, and from which minute on it stayed there. It is found with hindsight, so none of this can be known during the day.

**2. Does the majority say the side?** The picture of 09:45, ranked at 10:45; the 25 closest; the 60 minutes that follow. The side is the one to which more of the 25 go over those 60 minutes. The score of a day is the index's move over them, counted plus when it goes to that side and minus when not; a tie counts nothing. **Mark, all three:** the mean score is above nothing in 98 of 100 redraws; it stays above the mean of 25 paths drawn by lot from the same picture in 98 of 100, because all paths together lean a little by themselves; and it is above nothing in the years up to 2022 and in the later ones, each by itself. If it fails, the answer to the question is no, also where a neighbouring cell looks good.

- *Shown, judging nothing:* the same score for the 1, 5, 10, 25, 50, 100, 250 closest and for all of them; ranked after 15, 30, 60 and 120 minutes; over the next 15, 30 and 60 minutes and to the close. 128 cells, of which luck lights a few. So beside the number of cells that stand more than 2.05 spreads above nothing the report says how many do so by luck alone: each week's scores are turned over as one, by a coin, 2,000 times.
- *The minority,* shown: how often the index moves more than one usual move to a side in those 60 minutes when a fifth of the 25 or more do, against when none of them does.

Tests: on a made-up day that takes one of its own paths that path is found, with distance nothing; the bell's paths have the size asked for at every minute; on made-up days whose next hour follows the hour before in the paths and in the market the mark passes, on days without memory it does not; paths of one past day count once; a tie counts nothing; luck lights about 2 in 100 of the cells. Control: rank by the hour after the reading.

### The straddle's mean payoff on expiry days

E34:86. On an expiry day the paths' premium of the straddle at the money shall be right on average, or the page shows a decay that is not there. `pays.rs`.

**What is counted.** On every free expiry day, at 09:20, 10:30, 12:00 and 14:00: the straddle at the listed strike nearest to the index, kept to the settlement. Its payoff on a path is the distance between the strike and the path's settlement, the average of the last 30 minutes; the mean over the paths stands beside what was really paid out, both in the index's level. **The words,** for each of the four times, over all days, from whole weeks drawn again 2,000 times: *right* when what was paid out lies within 10 in 100 of what the paths said; *a fault* when it lies further away and the middle 98 of 100 redraws do not hold the paths' sum; *not known* otherwise. **Mark:** none of the four is a fault.

**The price beside it judges nothing.** Options cost more than they pay out on most days, so paths that lie below the price are no fault. Shown too: the years up to 2022 and the later ones.

Tests: payoffs by hand on made-up paths, with the settlement's average; on made-up expiry days drawn as the paths are the word is right, on days 25 in 100 livelier a fault. Control: pay out at the last minute's level in place of the average.

### Where the width of the prices comes from

`swap.rs`, the part `swap` of `check whatif paths`. It judges nothing. When the prices of mark C stand too narrow or too wide among those of the paths, it says which half is to blame. The start of 09:45, with 0 or 1 day left, the same options, ends and paths; each path keeps its past days.

| Reading | The index | Volatility |
| --- | --- | --- |
| `as_judged` | as the path drew it | the rule's answer and the path's own part |
| `the_index_as_it_went` | as the day really went | the rule's answer to that, and the path's own part |
| `volatility_as_the_rule_says` | as the path drew it | the rule's answer alone |
| `both` | as the day really went | the rule's answer alone |
| `the_forward_s_gap_as_it_went` | as the path drew it, but the gap between the forward and the index is the real day's | the rule's answer and the path's own part |

For each: on how many days the real price stood within the middle 90 and the middle 50 of 100, beyond either edge, and above the middle. In `both` every path has one price, so only the count above the middle says something: whether the rule leans to one side.

Beside the counts, how far it lies: the real price less the middle one of the paths, the median over the days in rupees, and on how many days the two are the same tick, for there the lot decides what is above and what below. All of it is told once more for the days whose index then stood below its start and for those where it stood above, since a far put and a far call err on different sides.

The real price is that of mark C, so [the settlement](#the-close-of-an-expiry-day) at the close of an expiry day.

Beside it, on expiry days: where the paths' middle price of a far option at the close is the smallest one there is, how often the last trade was 5, 10 or 15 paise or more. The settlement pays nothing for such an option, and still nobody sells it for nothing.

**With 2 or more days left** (`width.rs`, `with_more_days_left` in the same report; T92, written before it is run). There the question is not which half stands wrong but how much each part gives to the width. The same start, options and ends, and one part of the paths at a time taken out while the others stay: the index as it went; the height as the rule says, with the tilt and the bend lent; the tilt, and then the bend, as at the start; and the rule's volatility alone. For each reading two distances from the middle price, both as means over the days in rupees: how far a path lies from it, and how far the real price does. **A right width has both alike; their share is what the width would have to be multiplied by.** What a part gives is by how much the first distance shrinks without it. Told for 2, for 3 and for 4 or more days left and for all together, once more for the days whose index then stood below its start and above it, with the counts within the middle 90 and the middle half. It judges nothing, and no number is made from it.

**What the forward gains beyond the index** (`gap_gains.rs`, `what_the_forward_gains_beyond_the_index` in the same report; written on 29 December 2026 before it is run). A path takes the forward's gap from its past day, so a gain that is usual through a day comes along with it. Whether it is of the right size is told here, for every number of days left, after 60 minutes and at the close, after a fall and after a rise: the points the real forward gained beyond the index since the start, and the mean of the same on the day's paths whose index went to the same side; their difference with its range over redraws of the days. It judges nothing, and no number is made from it.

Tests: with nothing swapped the paths come back to the last bit; with one path's own index given, every path takes it and that path keeps its volatility; by the rule alone one index has one volatility; a day that halts ends the paths; the median in rupees, the ties and the two directions by hand; a day whose forward runs away from the index moves a call up and a put down in the gap's reading; with more days left, a part taken out is nothing at every minute and the others stay to the last bit, the first reading is that of the judged paths, the two distances and their share by hand. Controls: leave the own part in the reading `both`; the gap counted from the open in place of the start.

**The own part, looked at directly.** `own_part.rs`, the part `own_part` of `check whatif paths`. It judges nothing. A path's volatility is the rule's answer to its index, times the own part of a past day: that day's real volatility over the rule's. From 09:45, with 0 or 1 day left, after 60 minutes and at the close, on an expiry day at the last minute with a smile (15:00):

- *the real day's own part* on the index as it went, at the money and two places below and above, a place being the height at the start;
- *beside it the paths' own parts* as they are put on, each path on its own index: their middle, middle half and middle 90, and on how many days the real one lies above the middle and within each;
- *at the money also straight from the past days,* weighed as the dice weigh them: as the ratio that is put on, and as the difference of the two volatilities in the height at the start;
- *two places below and above also by the height alone:* the gap, the tilt and the bend of the smile stay as they were at the start, so the table tells apart whether far options stray with the height or with [the small moves](#small-moves-that-fade); then with the tilt alone put back, with the bend alone, and with the own part of the height told as one shift, by the same number of points at every strike, in place of a ratio. The gap has no column here: a place is counted from the forward, so the gap moves which strike lies there and not its volatility. What the gap does stands in the swap's last reading;
- *the small moves themselves,* the gap, the tilt and the bend, since the start: the real day's among those of the paths, and the middle distance of each from the middle of the lent ones; and how far they went on the past days of each year;
- *the same past days told by old and new, crossed:* the clock of their own day or today's, with the rule of their own year or today's. Clock and rule both learn, so a day of long ago may differ only because the years do, and the four together say which of the two it is. A past day from before the first rule is left out where its own rule is asked, and the share of the weight that stays is told;
- *the three places and the small moves once more among the paths on the day's side alone* (`own_part_side.rs`): those whose index then stands below its start where the day's does, or above it. A path's index and its smile come from two past days, so what a real smile does together with the index shows here as a middle that stands off the day's, where the column of all paths shows a width;
- by days left, by the judged year, by whether the index then stood below or above the start, and by the past days' own years.

**Does the own part come in spells?** `own_part_spells.rs`, in the same report. A lender's index is brought to today's size and its own part is lent as it was. So the judged days, on an expiry day and with 1 day left each by themselves, are ranked by today's expected size over India VIX and cut into thirds: calm, usual, lively. After 60 minutes, at the money, for each third: the middle distance of the real own part from the middle of the lent ones, and the middle distance of the lent ones from it. **One figure decides, written before it is read:** the lively third over the calm one. A form that raises a lent own part to the power of today's size over the lender's, which needs no number of its own, is worth a mark if that figure is above one in 95 of 100 redraws of the days for the real own part and not for the lent ones. If the table asks for a part of that power only, there is no form in between: it would be a number found on these days.

Tests: past days that grow dearer of themselves by a third and a real day by a tenth are told so at each place and in each telling; a past day told again has its own day's clock and the same prices; the four tellings differ from each other, and under [the form by the lender's own clock](#the-own-part-by-the-lenders-own-clock) those by the clock fall together; a day without a rule of its own is left out and its weight told; a tilt that wanders widens the far places by the tilt alone, not by the height, the bend or the shift; a shift moves a dearer place by a smaller share than a ratio does; the real day's gap by hand; the paths on the day's side by hand, and a tilt that goes with the index does so there where one past day lends both, not where two do; a real value among weighed ones by hand; the counts by group, direction and year. Controls: today's clock in the second telling; the rule's volatility of the path's index left out; the small moves left in; all paths in place of those on the day's side. For the spells: thirds by rank within each number of days left; a real own part that widens while the lent ones do not is worth a mark, both together or neither is not.

### The days behind each edge

`days_behind.rs`, the part `days_behind` of `check whatif paths`. It judges nothing, and the marks stay with the dice. In the form `whole_day` a line of the index is one past day, brought to today's size, so its outcomes can be had without dice: every past day once, by its weight. From 09:45, after 15 and 60 minutes and at the close:

- *the edge by weight:* the first outcome, from outside, at which the past days' weights reach one in 100. Beside it the edge of the drawn paths: how far it stands off, on how many days the real one lay beyond either, and on how many the two say something different. That is what the dice alone do, and what more paths would take away;
- *the days that make the outer one in 100:* how many there are, how much of it the heaviest one carries, and how far the edge moves without that day. That is what the past alone does, and no number of paths takes it away;
- *how many days the past is worth,* one over the sum of the squared shares.

Distances are told in parts of the way from the start to the edge. A past day that cannot lend one of the later runs has no line to the end; a day on which such days hold more than a tenth of the weight is not asked, and counted. A line that a halt stops lies outside every other, as in the marks. The other forms join several days in a line, so nothing is told of them.

Tests: each drawn line is the line of its past day to the last bit; a day without a minute later on ends at the join before it and is named; an edge on one heavy day and one made by four by hand. Control: the days without their weights.

### How often a right tool holds the marks

`right_tool.rs`, `right_tool_report.rs`; the part `right_tool` of `check whatif paths`, which is run only when it is named. It judges nothing and changes no limit; a limit is the operator's. Each mark is wide enough by itself. This asks what the whole list does together, on the very days that are judged.

- **Right tools.** On each judged day, from 09:45, 100 more paths are drawn as the paths are, with other dice. Each is taken for the real day and held against the day's paths as the real day is: the index, the prices after 60 minutes and at the close (at the expiry by the settlement), and the cooling after a hard move. A price is asked for only where the real day had one, on the same grid of 5 paise. One of them on each day, picked by the dice, makes one trial of the whole list, and 1,000 trials are made, with the days' true gaps, their India VIX and their days left. A tool is right here in the strictest sense: it knows its law exactly, where the real one learns it from past days. So the share that holds is the most a right tool can reach, not what it will reach. Where a drawn day comes from the same past day as some of the paths, the tie is broken by the dice.
- **Lively days in a row.** Real days are no strangers to each other. So the trials are counted twice: with each day's path drawn by itself, and as the real days follow each other. For that the real days are ranked by how large they were among their own paths, by their own order alone, and each trial takes whole blocks of 20 neighbouring days from that row, the start of each block drawn. So the likeness is the real one at every distance, also from one expiry day to the next.
- **Wrong tools.** The real day follows a law the paths do not know, at the paths' own usual size: *one size all day*, each day e^(0.35·z) times as lively; *a size that fades*, e^(0.15·z) for the day and a liveliness of e^(0.35·z) beside it that has faded by half after an hour. Both are brought to a mean square of one, so what is wrong is how unlike the days are and not how large. These laws have no volatility, so only the index's list is asked.
- **Told:** of the 1,000 trials, how many hold the index's list, the prices' and the cooling's, each by itself, the first two together and all three, and for each mark how often it was lost. The mark of the pin is left out, for it starts at another hour, and a real price's own noise is not in it.

- **The same in one year.** The marks B1, B2, C1 and C2 have a fixed width, 85 to 95 and 45 to 55 in 100, however few the days are. That fits the years taken together. In one year of 246 days luck alone moves a count further: by plain arithmetic a right tool holds the middle half in 89 of 100 years, and with only 100 days that have 0 or 1 day left in 73 of 100. So `in_a_year` counts the same trials on 246 judged days in a row, the first of them drawn, twice: `as_the_marks_stand`, and `wider_where_luck_asks`, where those four marks take what a right tool meets 999 times in 1,000 wherever that is wider than the fixed width. Beside it stands how often the wrong tools hold, which is the price of the wider one. It judges nothing; whether a single year is judged so is the operator's to say, before that year is opened.

What it leaves out: the choice of the form comes before the marks and is not repeated in a trial.

Tests: a drawn day is judged exactly as a real one that went the same way; its straddle closes at its settlement; blocks keep days alike that stand a week apart; the real days count by their order alone; paths of the days' own law hold nearly always, and far too narrow ones never; a year is a run of neighbours; a fixed width gives way on few days and never grows tighter; the figures for all days are the same with and without the year. Controls: the ties left in; blocks of one day.

### Shocks early and late in a run

E34:92. `shock_timing.rs`, `shock_timing_report.rs`; the part `shock_timing` of `check whatif paths`, which is run only when it is named. A run's index and its volatility come from two past days. If the one had its hardest minute early and the other late, a path cools at the wrong time. This asks whether that happens, and changes nothing.

For each hard leg on a path from 09:45, found as [the cooling](#the-two-tables-that-judge) finds it: does the largest one-minute move of the day that lent the index lie in the same half of the run as that of the day that lent the volatility, or in the other? The two groups are held beside each other, falls and rises apart, with the paths whose two days are one counted by themselves. Shown beside: by days left, whether a join lies in the hour after the turn, and how often the real day stands outside each group.

**The figure that decides, written before it is run:** on the free days of 2020 to 2022 alone, for a fall and for a rise: per day, the mean cooling of the paths with the two in different halves less that of the others, where both have at least 30 paths; how many days have them is told, so that a "no" from too few days is not read as one. They cool unlike if 97.5 of 100 redraws of the days lie on one side **and** the mean difference is at least a quarter of the usual spread of the paths on a day **[p]**. If neither a fall nor a rise says so, the idea is dropped, and no other split is looked for. If one does, that is a finding and not yet a form.

Tests: the half of the largest minute by hand; days that all jump early leave no path with the two apart, days that jump early and late in turn give both groups; every path the cooling counts is counted once; the figure that decides on days that agree, on days that disagree and on a difference too small to count; a year it may not read is left out. Control: the half counted from the open.

### The ends after sharp moves

`sharp.rs`, `sharp_ends.rs`; the part `sharp_moves` of `check whatif paths`, which is run only when it is named. It asks whether the paths are as wide as the market right after a sharp move, by how fast the move was. It judges nothing and changes nothing.

- **A sharp move** goes 50 points or more, in the points of its day, from the lowest or highest one-minute close since the last turn; the day's first minute is left out. It begins at the last minute within 10 points of that turn. It goes on to its furthest point and is over when half of it is taken back, at the latest 50 points (so never less than 25); then its furthest point is the next turn.
- **Asked** every 15 minutes from 09:45 to 14:45, with the closes known at that minute and nothing later: which was the last sharp move, how long did it take to its furthest point, and how old is that point? Young is at most 15 minutes, fast at most 15, slow more than 30. The starts between, after an older move and before the first one are told beside them.
- **Told**, 30 and 60 minutes ahead: how many real ends lie outside the middle nine tenths of the paths, on the side the move went to and on the other. **Every day counts once**, however many of its starts stand in a group; the same with every start once is shown beside it, and each year by itself. Whole weeks are drawn again 2,000 times to say in how many the days after fast moves have more outside than those after slow ones.

**The rule for the locked year, written before that year is read:** 12 or more of 100 ends outside after fast and young moves, 30 minutes ahead, **and** more than after slow and young ones in 90 of 100 redraws. Then one number for half an hour may be proposed; otherwise the question is closed. A year has few such days, so a weak spot of that size can be missed as well, and the answer says so.

Tests: moves by hand, each with its mirror; the ends of a move at 25, at half and at 50 points; a new way of less than 50 points leaves the old move the last one; each group at its edges; an end beyond either edge after a fall and after a rise on a made-up day; a day with four starts weighs what a day with one does; the rule holds only with both of its halves. Controls: a start that sees the minute after it; the turn counted from the open alone.

### T53: what if one share, or the banks, move

The operator, 26 December 2026 (ENG-39): "all of what-if goes in as 2.0.0". The question asked is "what if this share, or the banks, move by x% in the next hour?", from the chosen minute. **It foretells nothing: it answers an if.** Nothing of the shares enters the paths otherwise.

**Two readings, side by side.** A share seldom moves alone. "In past hours in which HDFC Bank fell 1%" is the one made here, most of those hours being hours of the whole market, and the answer itself says so in these words. The share alone, its weight in the index times x, is the other; it needs no path.

**Where it enters:** the first hour of each path is moved and stretched so that its end lies where the answer says, minute by minute by the clock, so the zigzag stays; volatility follows by the rule. The dice stay the same with and without the question, so the two clouds can be laid over each other. What follows the hour is drawn as always.

**Before it is built, written down here:**

- the form, made each year from the days before, and one definition of a share's usual hour;
- the size of a move up to which it is trusted, in usual hours, set on 2019 to 2022 and tested on the free days after; beyond it no answer, but the largest move that was tested, in percent for today;
- the starts at which it is offered: those at which both ranges hold for large moves; a width that grows with the hour only if that leaves too few;
- the lists of the 50 shares with their weights as they were published at each time, never today's for the past.

**Its marks:** the 50% and the 90% range hold as in B1 and B2, over all moves and over large ones alone. Without the knowledge of the share the same paths must fail for the large ones, or the question adds nothing.

It opens nothing of 2024 (the operator, 26 December 2026).

**As it is built, 29 December 2026, written before a real hour is read.** `shares.rs`, `share_days.rs`, `mover.rs`, `given.rs`, `given_seen.rs`.

- *Asked for* the five heaviest shares of the morning, and for the banks of the index as one: their weights together, their moves as the weighed mean. The weights are those of the last list published before the day and at most 240 days old; without one the answer is `no_weight`.
- *Two measures.* A share's size against the index's: the root of its summed squared 5-minute moves over the index's, over the 20 days before, of which 14 must be held (`no_prices` otherwise). The unit of an hour: what the paths' own formula of size expects of the index for these 60 minutes, at this minute of this day, by the clock.
- *What comes along.* On every full hour from 09:45, 10:45, 11:45, 12:45 and 13:45 of all days before, the rest of the index (without the share, over one less its weight) against the share's move, both in their units: a line whose slope changes beyond two usual hours on either side, and a spread around it that may grow with the move and never shrinks. A usual hour is the root of the mean square of the share's own moves in these units. Made anew for each day from the days before it, from 500 hours on.
- *On a path.* Its first hour is made of runs of past days; the share's moves on those days, brought to today's size, are the share's own move on this path, and the rest of the index is the rest. The answer is the weight times the move asked for, plus what usually comes along, plus what of this path's rest its own share does not explain, narrower or wider as the spread is at the move asked for. A path whose past day lacks the share is left out, and with fewer than half of the paths left there is no answer (`no_prices`). The dice are not thrown again. The answer says on how many paths it rests.
- *The path* is moved to its answer over the 60 minutes, by the clock; what follows the hour is made anew from the same past days, so it remembers the hour.
- *Refused:* more than 4 usual hours for a share or 3 for the banks (`beyond_tested`), a start after 14:15 (`too_late`).

**The test,** the part `given` of `check whatif paths --shares <folder>`; the folder is written once by `check whatif shares` from the shares' minutes, the lists and the members. On each free day with a list, at the five starts, the move that came is given and the index's own hour is held against the answers. *The marks:* the 90% and the 50% range as in B1 and B2, for each place of the morning (the heaviest to the fifth, the banks), over all moves and over moves of 2 usual hours or more. *Beside it:* the same paths without the knowledge, which must fail for the large moves, and how much smaller the average miss becomes. A start is offered for the shares only where all five places hold both and the paths without the knowledge fail for the large moves, for the banks where that is so of the banks; nothing is widened to make it fit. Until then the page does not ask the question.

*How often a right tool holds a start,* told beside each start and for nobody to pass: at five places with two ranges for all moves and for the large ones, luck alone can break a list. So for each start the real place of every day is drawn by the dice instead, 2,000 times, on the same days with the same large ones, and the same marks are read; once as if a day stood alike for all five shares, since it is one hour of one index (equally far up each share's own count of paths), and once as if each stood by itself. The truth lies between. It moves no limit and offers nothing (`given_right.rs`).

Tests: a path's answer by hand from its past days; a bent path starts where it did, arrives at its answer and keeps its past days, and without a move it is the path it was; nothing of the day asked about or later changes an answer but the move itself; each refusal at its limit; on markets that are the tool's own paths the share's move narrows the answer and the range holds. Control: give another path's move.

**Run on the open days on 29 December 2026: passed** at all five starts, for the shares and for the banks. So the page may ask the question.

**On the page, written before it is built.** `shares_held.rs`, `share_asked.rs`, `GET …/what-if/share` ([answers.md](answers.md#what-if-a-share-moves)), `ShareMoves.tsx` ([page.md](page.md#t53-what-if-one-share-or-the-banks-move-on-the-page)).

- **Between the tested hours.** The line and its spread are one for all hours, the size of an hour follows the clock minute by minute, so nothing jumps at a tested hour and nothing has to be taken from the nearest one. What lacks is the test. So the same one runs once more at 10:15, 11:15, 12:15, 13:15 and 14:15, the part `given_between`, by the same marks; nothing is learned at these starts. A minute is offered where the tested start before it and the one after it both hold. Without that second run a minute is offered at the tested starts alone. **Run on 29 December 2026:** the banks hold at all five; the shares hold at some of them, and `offered.json` says where. A start that holds between two that do not offers nothing, since a question that is open for one minute helps nobody.
- **What says that it passed.** `check whatif paths` writes `offered.json` beside its report when one of the two parts was asked: the underlying, the rule's fingerprint, the form, the starts that were tested and those that hold, for the shares and for the banks. The server reads it from the folder of the shares and offers nothing without it, or when it belongs to another underlying or form of the paths (`not_tested`). The rule's fingerprint is there to be read and not compared: what was tested is where the index goes, and a newer price rule changes no path's index. No sentence in the program says that a test has passed.
- **The answer is the hour's, and the index's.** That is what was tested. The levels of the paths at each of the 60 minutes, moved to their answers, as five lines: 5, 25, 50, 75 and 95 of 100 paths. Beside them where the same paths lie after the hour without the knowledge, and what the share's weight alone does to the index. What follows the hour and what options would cost are not told: neither was held against real days.
- **How far one may ask:** the largest move that was tested, in percent for this minute of this day. The page offers no more.
- **Files on the server:** `whatif/shares/`, the folder that `check whatif shares` writes, with the lists (`weights.csv`) and the members (`members.csv`) beside the tables. After the nightly scan the `market_scan` job adds to each table the days it lacks, one table in memory at a time, by the lists as they stand; a day whose weight was written by an older list than it should have been is made again. A day on which a share has no price at all, or one of the banks none, is read again as long as it lies among the last 30: a share's file may come later than the index's. It counts as gained only when something came of it. A share that a new list brings among the five gets a table of its own that way. The job's report says how many days each table gained, and for each share the size of its hours over the last 20 days beside that of the days before: two sources of minutes that do not fit each other show there first. On a running day the weights are those of the last list, the sizes those of the 20 days before.

Tests: between two starts that hold a minute is offered, beside one that does not it is not; an `offered.json` of another form or underlying offers nothing; the answer's lines begin at the index of now and end where the test's own answers end; a share whose table ends early is told with its last day; a running day is answered without a row of its own; the tables with a day added are those made at once, to the byte; one press asks once. Control: the offer taken from the tested starts alone, whether they held or not.

### T49: the last half hour of a monthly expiry day

The last half hour of a monthly expiry day moves further than that of a weekly one. **The clock is left alone,** since option prices ask for no weight of its own. In the paths that run is drawn from **every** past day's last half hour, since no volatility is read there and the monthly days alone are too few to draw from, and sized as monthly ones: (the size of monthly days over that of all days) to the power n ÷ (n + 30), n being the monthly days before. So few days pull the size toward every day's. The 30 is one guess, made after two plainer sizes had missed.

**Which day it is:** the weekly expiry falls on a Thursday to August 2025 and on a Tuesday since, or on the trading day before a holiday; it is the monthly one when the same weekday a week later lies in another month. `check whatif paths` holds that rule against the expiry the next day carries, and names every day on which they disagree. For another index than NIFTY 50 no rule is written, so nothing changes there.

**How it is built** (`last_half.rs`, `monthly.rs`): from 15:00 the rest of the day is one run of its own with dice of its own. A day's size is what its half hour moved over what the formula said at 15:00. A past day of any kind lends its steps and India VIX, and nothing of its smile. It applies only where the settlement is the mean of the last half hour.

**It has to pass** (`check whatif paths`, the part `last_half`, asked at 15:00): the 90% range of the real size over the drawn one holds 1, by whole days, on the monthly days from 2020, 20 of them or more; days that are no monthly expiry are unchanged to the byte. Beside it stands the same figure at every day's size, and `free_days.json` says `monthly_half_hour_passed`. Until then a start on a monthly expiry day carries a warning.

Tests: the size by hand; no day without a monthly expiry changes a byte; a later monthly day changes no earlier size; on a made-up market whose monthly half hour is twice as large the drawn one comes near it as the days grow. Control: draw from the monthly days alone.

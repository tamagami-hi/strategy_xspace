# What-if paths from a moment of a replay: what the research says

2026-12-25. This joins two research reports into one, for the operator to read, question and decide on. Its questions were answered on 2026-12-26, and [the plan](../../plans/next/board/e34-what-if/README.md) was approved the same day; where the two differ, the plan holds. Nothing is built yet.

The two full reports, with every source linked and marked: [the models](../reports/2026-12-25/what-if-models.md) and [how firms, exchanges and tools do it](../reports/2026-12-25/what-if-in-production.md).

## 1. The idea, and the answer in short

**The order, set by the operator on 2026-12-25:** first the market itself, as exact as our data allows; the strategies only after that part is finished and they are satisfied with it.

- **Part one, the market.** Stop a replay at a moment, say 09:45 with NIFTY at 25,447. Ask "what if it goes to 25,127 by noon", or ask for an extreme day, or let the tool draw many ways the day could go. For each one the tool shows the index minute by minute and **every price of the option chain, puts and calls**, adjusted as the real market would adjust them.
- **Part two, later.** Put a strategy on those same scenarios and see where it stands at each point.

**The answer.**

1. **Part one can be done on one server.** 2,000 paths, a step a minute, with a chain of 200 contracts along each: about 132 million option prices, some 5 seconds on one core (an estimate from published speeds, not a measurement of ours).
2. **Nobody seems to offer it.** The research found payoff sliders, replays of past days, and tools that shuffle past trades. It found none that moves the index along a path and the whole chain with it by measured rules. That is "not found", not proof.
3. **The parts are known.** Clearing houses, banks and market makers use each of them every day.
4. **The hard part is not the paths.** It is how volatility moves with the index, and proving on past days that our prices are right.
5. **One number is missing from the literature:** how strongly the volatility of NIFTY and SENSEX options with under a week left reacts to the index. It can be measured from our own data, and should be before anything is built.

**What "exact" can mean.** The tool can learn how large and how fast NIFTY's moves are, and how the chain answers them, and show its error in rupees against real days. It cannot know which way the market will go.

## 2. Part one: the market

### Step 1: the index's path

**Recommended: replay past surprises, scaled to today.** Its name is *filtered historical simulation*. Take a real past move, divide it by how big a move was expected at that time, and multiply by how big a move is expected now.

> *Example.* One past day NIFTY fell 0.60% between 10:00 and 10:30, when 0.30% was the usual size. That is a surprise of −2. Today the same half hour usually moves 0.20%. So this path falls 0.40%, about 102 points from 25,447.

- Real crashes, real gaps and the real lean towards falls stay in, because they come from history and not from a bell curve.
- Moves are taken in short runs, so that wild minutes follow wild minutes.
- The open, the lunch hour, the close and the night each keep their own size. About 39% of NIFTY's daily variance arrives overnight.

**Why this one.** SEBI prescribes the same method to clearing corporations as one of their stress tests, and CME uses it for equity options. In the researcher's check of six simple methods on NIFTY, 2018 to 2026, it was the only one the data did not reject. Most of NIFTY's "fat tail" is only volatility changing from month to month, and this method knows today's volatility.

**Extremes stay apart.** A 3%, 5% or 8% fall, a gap, or a repeat of 4 June 2024 are shown as named cases **with no chance attached**. NIFTY has closed 5% or more down on only six days since 2018. Nobody can put an honest number on the seventh.

Your two examples are ordinary days, not extremes: 25,787 and 25,127 are both under two normal days' moves at 12% volatility. The tool needs both kinds, clearly labelled.

**Three ways to ask for a path:**

| You ask | The tool does |
| --- | --- |
| "What if NIFTY is at 25,127 by noon?" | Draws many paths and keeps those that get there by then, so the way down looks like a real way down and not a straight line. For a level that almost no path reaches, it scales the nearest ones and says so |
| "Show me an extreme day" | Repeats a real one from the same moment, such as 4 June 2024, or a fall of 3%, 5% or 8%, sized to today's level |
| "Show me what could happen" | Draws thousands of ordinary and wild days in the shares in which history had them |

The first row is this report's own suggestion, not something a source showed.

### Step 2: price the whole option chain along each path

**Recommended: start from the real chain at that moment, then move it by a measured rule.** You said no flat volatility and no wrong prices. The research agrees strongly.

When NIFTY falls, two things happen to the volatility the options are priced at:

- **The smile travels with the index.** Its shape stays about the same around the new level.
- **Its height rises.** How much is one number, R: 0 means the height does not react, and a larger R means it rises more. For options with 30 days left, R is about 1.4 for NIFTY and for the S&P 500.

> *Example.* Monday 09:45, NIFTY 25,447, options expiring Tuesday, at-the-money volatility 12%. NIFTY falls to **25,127 by noon**. The smile is invented but realistic. Prices are per unit, recalculated here a second time.
>
> | Rule for volatility | At the money | 25,000 put (was ₹4.0) | 24,700 put (was ₹2.4) |
> | --- | --- | --- | --- |
> | Flat, 12% everywhere | 12.0% | ₹20.9 | ₹0.2 |
> | The smile travels, height fixed (R = 0) | 12.0% | ₹24.5 | ₹3.0 |
> | **The smile travels and rises (R = 1.4)** | 14.1% | **₹33.8** | **₹5.6** |
> | It rises more (R = 2) | 15.0% | ₹38.0 | ₹7.0 |
> | Each strike keeps its own volatility | 15.1% | ₹44.4 | ₹15.9 |

Read the last column. Flat volatility says a far put **lost** 90% of its value in a sell-off, which is absurd. And for someone short the 25,000 put, the loss is ₹17 by the first rule and ₹40 by the last. **The volatility rule matters as much as the path.**

Three more things the evidence says:

- **Short expiries move more.** The US options clearing house found one-week volatility moving about twice as much as one-month, and had to correct its own model for it. At one to three days left the published rules disagree by a factor of two. That is the number to measure.
- **Falls and rises are not mirror images.** A 1% fall lifts India VIX by about 0.96 points; a 1% rise lowers it by about 0.40.
- **The index explains less than half of it.** Volatility also moves on its own, so the tool must add that random part. Otherwise losses from volatility alone never appear.

**Always the full price, never a shortcut from Greeks.** In a worked case with two days left, a 3% fall and volatility up 8 points, a short strangle lost 315 points by full pricing and only 99 by delta, gamma and vega.

### Step 3: show the market, not only a line

1. **The chain at any minute of the path:** calls and puts side by side, each price beside what it was at the start, with its volatility.
2. **Both wings through time:** the at-the-money straddle, a far put and a far call along the path, as the replay's charts draw them today.
3. **A table of index move by volatility move,** every cell fully priced. This is what professionals look at. It needs no probability.
4. **50 to 100 paths drawn together.** Clicking one opens it as a day of the replay.
5. **How sure we are:** the range our prices would fall in, from the tests of section 4, printed beside them.

What it must get right on imagined paths:

- **Sudden jumps matter more than small steps.** One-minute steps are enough to begin with, and 5-second steps on expiry day.
- **Spreads widen when the market runs.** On 5 August 2024 spreads on VIX options widened up to ten times. Our per-second chains hold bid and ask, so NIFTY's own widening can be measured.
- **Expiry afternoons are special.** Since 7 December 2026 expiring index options settle on a volume-weighted average of the last 30 minutes, and stop trading at 15:30. Our engine already settles each date by the rule of its own day, and its dates were checked against SEBI's circular. The simulated paths must use the same rule.
- **Trading halts** at index moves of 10%, 15% and 20%.

## 3. The one idea to be careful with: there are two kinds of chance

Think of home insurance. If you worked out how often houses burn from the premiums people pay, you would get too high a number, because premiums include the insurer's reward for taking the risk. **Option prices are premiums.** The chances they imply are not how often things happen.

| | From past moves | From option prices |
| --- | --- | --- |
| It answers | How often has this happened? | What does the market charge for it? |
| Use it for | Drawing and counting the paths | Pricing options along a path |

> *Example.* From 25,447 at Monday 09:45 to Tuesday's close: at the options' own 12% volatility, the chance of **ending** below 25,127 is 3.5%. If real volatility runs at 85% of that, it is 1.7%. The chance of **touching** 25,127 on the way is about double, 7%. For a stop-loss, touching is what counts.

**The trap to remember for part two.** If the paths are a little calmer than the options assume, *every* option-selling strategy shows an average profit. We would have put that profit in ourselves. So the tool may one day compare risks and show where losses are. It must **never** present an average profit as an edge.

## 4. How we would know that it is right

You own what most tools lack: years of recorded days to test it against.

| Test | How | It passes when |
| --- | --- | --- |
| The volatility rule alone | Stop at a past moment, feed in the move that really came, compare our prices with the real chain | It beats flat volatility and the simple rules, in rupees |
| The paths alone | At hundreds of past moments, see where the real day landed among our paths | Our 90% range held about 90 times in 100, on calm and wild days both |
| Both together | From a past 09:45, the real chain at noon and at the close against the chains of our paths | Real prices of near and far strikes, calls and puts, fall inside our range as often as claimed |

**What can be proved is limited by days, not by seconds.** Per-second index chains start on 1 September 2026: about 80 trading days, enough for the volatility rule and the spreads, far too few for rare losses. Those need the one-minute history: NIFTY's index from December 2017 and its options from October 2018, SENSEX's options from August 2023.

**A warning from history.** The fund LJM lost over 80% in two days in February 2018. The US regulator alleged that its own system had been printing far worse scenarios than it told its investors, and nobody used them. A tool's bad news has to be impossible to skip.

## 5. What it can never say

- "This path has a 4% chance." One path has no chance; only a group of paths has.
- Which way the market will go.
- A chance for an 8% fall.
- That a far strike's price is exact to the paisa. It can say how far off it usually is.
- Anything about an event the past does not contain. On Budget, RBI and election days history understates, and the option prices know better, so the tool should warn.

## 6. What we have, and what is missing

| Needed | Today |
| --- | --- |
| Years of index and option minutes, India VIX with them | Held. Trades only: these candles have no bid or ask |
| Bid and ask, per second | Held for index chains from 1 September 2026 |
| A replay that shows a day and its chain minute by minute | Built; it plays recorded days only |
| Settlement by the rule of each date | Built |
| For part two: an engine for a strategy's own rules and charges | Built |
| Implied volatility and Greeks from prices | Built, on calendar time. The simulator needs a second clock that follows how much the market really moves by hour |
| A curve through the chain's volatilities that cannot give impossible prices | Missing |
| The path generator | Missing |
| The volatility rule for short expiries, and spreads against speed | Missing, to be measured |
| The checks of section 4 | Missing |

## 7. Suggested order, small steps

1. **Measure, build nothing in the app.** From our own data, for NIFTY and SENSEX: how volatility answers the index by days left and by direction, how the smile's shape moves, how spreads widen with speed. The answer is a short report. If it shows no stable rule, the design changes before any code exists.
2. **The market, first version.** The three ways to ask for a path, the moved chain, the views of step 3, and the tests of section 4 on hundreds of past moments. It is finished only when those tests pass.
3. **Our own closer copy of the market.** Where the first version misses, let the smile's tilt and curve move on their own, let volatility remember the path, and blend past moves with option prices, which beat either alone at one day and one week in a study of the S&P 500. Each addition stays only if it lowers the error on days it has not seen. One classic model with jumps runs beside it as a cross-check.
4. **Part two, on the operator's word:** strategies on the same scenarios.

**Left out on purpose:** machine-learned path generators (their ranges came out too narrow, and they need far more days than we have), Heston and "rough" volatility models (poor on options with days left, or slow), one-second paths for whole days, and any single "probability" headline.

## 8. Decisions for you

| # | Question | Recommended |
| --- | --- | --- |
| 1 | May the measurement start now (step 1 above)? | Yes. It is a study on data we hold, not a build |
| 2 | NIFTY and SENSEX first, the others later? | Yes. They have the most data |
| 3 | How far ahead should a path run? | To the day's close first; then over nights to the expiry, with gaps drawn from past nights |
| 4 | When is it exact enough? | When it beats the simple rules on days it has not seen, and its stated range holds as often as claimed. You then judge it on days you know |
| 5 | Which extreme days belong on the list? | 4 June 2024, 24 February 2022, 23 March 2020, and falls and rises of 3%, 5% and 8%. Add your own |
| 6 | Show chances beside the paths from the start? | No. Only once the tests pass, with the options' number beside history's |
| 7 | Will anyone but you see it? | If yes, SEBI's rules on showing simulated results must be looked up first; the research did not cover them |

**Kept for part two:** what a strategy test should help decide, the loss to search for, and how its exits fill in a fast market. In a worked case, a check every minute instead of every second changed the average loss at a 30% stop by under 2 percentage points, while sudden jumps changed it by 8.

## 9. How far to trust this report

- **Checked here a second time:** the option prices of section 2, the chances of section 3, the settlement rule against SEBI's circular, and what section 6 says we hold.
- **From sources the researchers read:** the clearing houses' methods, the published studies, the LJM case.
- **Weak evidence:** R = 1.4 for NIFTY comes from one person's unreviewed project on closing prices; it agrees with the published S&P 500 figure. The researcher's own NIFTY checks use public daily closes and are unreviewed.
- **Not found anywhere:** R for options under a week, for moves within a day, or for SENSEX; NIFTY's option spreads in fast markets; any firm's current shock sizes. The one look inside a large option market maker dates from 2014.

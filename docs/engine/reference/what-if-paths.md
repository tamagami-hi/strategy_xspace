# What-if paths from a moment of a replay: what the research says

2026-12-25. Nothing is built or planned yet. This joins two research reports into one, for the operator to read, question and decide on. The plan comes after that, and the build only after the plan is approved.

The two full reports, with every source linked and marked: [the models](../reports/2026-12-25/what-if-models.md) and [how firms, exchanges and tools do it](../reports/2026-12-25/what-if-in-production.md).

## 1. The idea, and the answer in short

**The idea.** Stop a replay at a moment, say 09:45 with NIFTY at 25,447. Let the tool draw many possible ways the rest of the day could go, move the whole option chain along each one, run your strategy with its own rules on each, and show which paths lose money, which make money, and what the losing ones have in common.

**The answer.**

1. **It can be done on one server.** 2,000 paths, a step a minute, four option legs: about 2.6 million option prices, well under a second of calculation (an estimate from published speeds, not a measurement of ours).
2. **Nobody seems to offer it.** The research found no broker or vendor tool that runs a trader's own stops, adjustments and re-entries over simulated paths. Tools offer payoff sliders, or shuffle past trades. That is "not found", not proof.
3. **The parts are known.** Clearing houses, banks and market makers use each of them every day.
4. **The hard part is not the paths.** It is how volatility moves with the index, how orders fill in a fast market, and being honest about chances.
5. **One number is missing from the literature:** how strongly the volatility of NIFTY and SENSEX options with under a week left reacts to the index. It can be measured from our own data, and should be before anything is built.

## 2. How the tool would work, step by step

### Step 1: draw the paths

**Recommended: replay past surprises, scaled to today.** Its name is *filtered historical simulation*. Take a real past move, divide it by how big a move was expected at that time, and multiply by how big a move is expected now.

> *Example.* One past day NIFTY fell 0.60% between 10:00 and 10:30, when 0.30% was the usual size. That is a surprise of −2. Today the same half hour usually moves 0.20%. So this path falls 0.40%, about 102 points from 25,447.

- Real crashes, real gaps and the real lean towards falls stay in, because they come from history and not from a bell curve.
- Moves are taken in short runs, so that wild minutes follow wild minutes.
- The open, the lunch hour, the close and the night each keep their own size. About 39% of NIFTY's daily variance arrives overnight.

**Why this one.** SEBI prescribes the same method to clearing corporations as one of their stress tests, and CME uses it for equity options. In the researcher's check of six simple methods on NIFTY, 2018 to 2026, it was the only one the data did not reject. Most of NIFTY's "fat tail" is only volatility changing from month to month, and this method knows today's volatility.

**Extremes stay apart.** A 3%, 5% or 8% fall, a gap, or a repeat of 4 June 2024 are shown as named cases **with no chance attached**. NIFTY has closed 5% or more down on only six days since 2018. Nobody can put an honest number on the seventh.

Your two examples are ordinary days, not extremes: 25,787 and 25,127 are both under two normal days' moves at 12% volatility. The tool needs both kinds, clearly labelled.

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

### Step 3: run your strategy on every path

The same engine as a backtest, so stops, targets, adjustments and re-entries behave exactly as they do today. What it must get right on imagined paths:

- **One-minute steps are enough to begin with,** and 5-second steps on expiry day. In a test, going from a minute to a second changed the average loss at a 30% stop by under 2 percentage points; allowing sudden jumps changed it by 8. Jumps matter more than small steps.
- **Spreads widen when the market runs.** On 5 August 2024 spreads on VIX options widened up to ten times. Exits should pay a spread that grows with the move, and a stop may fill late or not at all.
- **Expiry afternoons are special.** Since 7 December 2026 expiring index options settle on a volume-weighted average of the last 30 minutes, and stop trading at 15:30. Our engine already settles each date by the rule of its own day, and I checked its dates against SEBI's circular. The simulated paths must use the same rule.

### Step 4: show the result so that it cannot mislead

1. **Loss first, in counts:** "23 of 100 paths lose; 4 lose more than ₹X (between 3 and 5)."
2. **A table of index move by volatility move,** every cell fully priced, the worst one marked. This is what professionals look at. It needs no probability.
3. **50 to 100 paths drawn, coloured by result.** Clicking one opens it in the replay with its fills.
4. **What the losing paths share,** as one plain rule, such as "a fall below 25,100 before noon", tested on fresh paths before it is shown.
5. **How the answer changes** when the volatility rule or the spread changes. If two strategies swap places, say so.

## 3. The one idea to be careful with: there are two kinds of chance

Think of home insurance. If you worked out how often houses burn from the premiums people pay, you would get too high a number, because premiums include the insurer's reward for taking the risk. **Option prices are premiums.** The chances they imply are not how often things happen.

| | From past moves | From option prices |
| --- | --- | --- |
| It answers | How often has this happened? | What does the market charge for it? |
| Use it for | Counting the paths | Pricing options along a path |

> *Example.* From 25,447 at Monday 09:45 to Tuesday's close: at the options' own 12% volatility, the chance of **ending** below 25,127 is 3.5%. If real volatility runs at 85% of that, it is 1.7%. The chance of **touching** 25,127 on the way is about double, 7%. For a stop-loss, touching is what counts.

**The trap, and it is the main danger of this design.** If the paths are a little calmer than the options assume, *every* option-selling strategy shows an average profit. We would have put that profit in ourselves. So the tool may compare risks and show where the losses are. It must **never** present its average profit as an edge.

## 4. How we would know that it is right

You own what most tools lack: years of recorded days to test it against.

| Test | How | It passes when |
| --- | --- | --- |
| The volatility rule alone | Stop at a past moment, feed in the move that really came, compare our prices with the real chain | It beats flat volatility and the simple rules, in rupees |
| The paths alone | At hundreds of past moments, see where the real day landed among our paths | Our 90% range held about 90 times in 100, on calm and wild days both |
| Everything together | Common straddles, strangles and spreads: our range of results against what happened | The losses are covered as often as claimed |

**What can be proved is limited by days, not by seconds.** Per-second index chains start on 1 September 2026: about 80 trading days, enough for the volatility rule and the spreads, far too few for rare losses. Those need the one-minute history: NIFTY's index from December 2017 and its options from October 2018, SENSEX's options from August 2023.

**A warning from history.** The fund LJM lost over 80% in two days in February 2018. The US regulator alleged that its own system had been printing far worse scenarios than it told its investors, and nobody used them. A tool's bad news has to be impossible to skip.

## 5. What it can never say

- "This path has a 4% chance." One path has no chance; only a group of paths has.
- "This strategy makes money." See section 3.
- Which way the market will go.
- A chance for an 8% fall.
- That a far strike's price is exact, or that your size would fill there.
- Anything about an event the past does not contain. On Budget, RBI and election days history understates, and the option prices know better, so the tool should warn.

## 6. What we have, and what is missing

| Needed | Today |
| --- | --- |
| Years of index and option minutes, India VIX with them | Held. Trades only: these candles have no bid or ask |
| Bid and ask, per second | Held for index chains from 1 September 2026 |
| An engine for the strategy's own rules, charges and settlement by date | Built |
| Implied volatility and Greeks from prices | Built, on calendar time. The simulator needs a second clock that follows how much the market really moves by hour |
| A curve through the chain's volatilities that cannot give impossible prices | Missing |
| The path generator | Missing |
| The volatility rule for short expiries, and spreads against speed | Missing, to be measured |
| The checks of section 4 | Missing |

## 7. Suggested order, small steps

0. **Measure first, build nothing in the app:** the volatility response by days left and direction, and the spread against speed, for NIFTY and SENSEX. The answer is a short report. If it shows no stable rule, the design changes before any code exists.
1. **First version:** the table of moves; 2,000 paths on the screen and 10,000 in the background for the rare losses; the moved chain; your strategy on each path; the losing paths and what they share; the check on past days.
2. **Second version, if the first earns it:** the smile's tilt and curve moving on their own; past moves and option prices blended into one forecast, which beat either alone at one day and one week in a study of the S&P 500; one classic model with jumps running beside it as a cross-check.

**Left out on purpose:** machine-learned path generators (their ranges came out too narrow, the wrong fault for a risk tool), Heston and "rough" volatility models (poor on options with days left, or slow), one-second paths for whole days, and any single "probability of profit" number.

## 8. Decisions for you

| # | Question | Recommended |
| --- | --- | --- |
| 1 | What should it help you decide first: how large a position, whether to enter, which of two strategies, or when to leave? | How large. The loss side is what it can answer best |
| 2 | Show chances from the start? | No. Tables, paths and losing conditions first; counts once the check on past days passes, with the options' number beside them |
| 3 | What loss should it search for the likeliest way to reach? | Your own figure: rupees, or a share of the margin |
| 4 | How far ahead should a path run? | Until the strategy is out, at the latest its expiry; nights drawn from past nights |
| 5 | May the volatility response and the spreads be measured now? | Yes. It is a study on data we hold, not a build |
| 6 | Should exits pay a wider spread in fast moves, and may a stop fail to fill? | Yes to both. Results look worse and are truer |
| 7 | Will anyone but you see it? | If yes, SEBI's rules on showing simulated results must be looked up first; the research did not cover them |

## 9. How far to trust this report

- **Checked here a second time:** the option prices of section 2, the chances of section 3, the settlement rule against SEBI's circular, and what section 6 says we hold.
- **From sources the researchers read:** the clearing houses' methods, the published studies, the LJM case.
- **Weak evidence:** R = 1.4 for NIFTY comes from one person's unreviewed project on closing prices; it agrees with the published S&P 500 figure. The researcher's own NIFTY checks use public daily closes and are unreviewed.
- **Not found anywhere:** R for options under a week, for moves within a day, or for SENSEX; NIFTY's option spreads in fast markets; any firm's current shock sizes. The one look inside a large option market maker dates from 2014.

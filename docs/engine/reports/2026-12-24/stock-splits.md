# E31 T13: a stock's run across a split or bonus (2026-12-24)

**Result: a stock run that touches a contract from before a split can be wrong without saying so.** Nothing is wrong after the split, once every contract traded was listed after it. Since the lot table begins (the 29 September 2026 expiry) this concerns two F&O stocks, **TECHM** (1:1, from 30 November 2026) and **BOSCHLTD** (1:20, from 23 December 2026). For any earlier split a run is refused by name, for want of a lot. Nothing is fixed here. The operator took the first of the options in §3 the same day (ENG-23); it is planned for 2026-12-25, in a release of its own.

**What this records:** 17 requests on `beonedge`'s test stack, version `1.6.1-dev.2033.gad8ce3c30`, whose program code is that of live's 1.7.0 (no file of `crates/`, `migrations/` or `python/` differs), between 16:10 and 16:30 IST. The older splits, which the test stack refuses, were run on a throwaway copy of 1.7.0 on another computer, with lots entered for the purpose. This is evidence about prices and quantities, not a study: no profit figure is given.

## 1. What the files hold

**FYERS does not adjust "the cash candles alone"**, as [the feed's report](../../../market_data/reports/2026-12-24/e29-feed.md#fyers-adjusts-the-cash-candles-and-some-contracts) first said. It depends on when a contract was downloaded:

| The contract | Cash | Future | Option strikes | Option prices |
| --- | --- | --- | --- | --- |
| **A.** Expired before the split (TECHM November 2026, BAJFINANCE May 2025, CONCOR June 2025) | new scale | old | old | old |
| **B.** Alive at the split, downloaded after it expired (RELIANCE October 2024, CONCOR July 2025, BAJFINANCE June 2025) | new | old, but **the day's first open, and on some contracts the last minutes, on the new** | new, or each option twice, under its old and its new strike | old |
| **C.** Alive at the split, downloaded while still alive (TECHM December 2026) | new | new | new | **old** |
| **D.** Downloaded before the split (BOSCHLTD up to 21 December 2026) | old | old | old, and the new ones too where the chain was written after it | old |

- **An option's price is never adjusted**, in any case seen. TECHM's 900 call was sold at 70.40 on 25 November and at 35.20 on 30 November, with the cash near 900 on both days.
- **The step can sit on the wrong day.** BOSCHLTD's price fell on 23 December. In our files it falls on the 22nd, for the cash and the future alike, because the 22nd was downloaded after the split and the 21st before it. The archive has both at about 56,500 on the 22nd.
- **One candle can hold both scales.** RELIANCE's October 2024 future opens at 1,341.42 on 23 October and closes the day at 2,689.95.
- **An option can be listed twice.** On 21 December 15 of BOSCHLTD's calls stand under two strikes, such as 56,500 and 2,825, with the same closes. On 2 December, written before the split, none does.
- **How often:** of 216 F&O stocks since 2018, comparing the cash with the nearest future, 61 show a step of 7% or more, 68 steps in all. A few are not splits.

**The lot table holds one lot for a contract, the newest.** When a split changes a living contract's lot, `lot_plan` corrects or adds that expiry's row. So BOSCHLTD's December contracts read 500 for the whole of their life, where NSE's files say 25 up to 21 December, and TECHM's read 1,200, where they say 600 up to 26 November. Seven other stocks' lots changed inside a contract's life, all on 27 October 2026, with no step in price.

## 2. What a run does

Entry at 09:16 and exit at 14:59; overnight, in at 15:00 and out next day at 09:20. "Silent" means no event, label or warning.

| Run | Before the split | Said? |
| --- | --- | --- |
| Any F&O leg, expiry before 29 September 2026 | refused, `no_lot_size`, naming the expiry | yes |
| Stock options per second | refused, `E_STOCK_OPTION` | yes |
| A daily bar of a stock (`bar(spot, "1d")`) | refused on candles (SPEC-43; read in the code, not run) | yes |
| ATM or premium strike, case A, split of 1:1 or more | no trade: the adjusted spot is far outside the old strikes. TECHM on 20 and 23 November, BAJFINANCE on 27 to 29 May 2025 | yes, `atm_off_axis`, but not why |
| ATM strike, case A, small bonus | **the wrong strike is looked for.** CONCOR (1.25) on 23 to 26 June 2025: spot 586 to 605 among strikes 580 to 900, the real price near 740. No candle there, so no entry | only `entry_missed`; with a candle it would trade it |
| ATM or premium strike, case C | the right contract, **at twice its price for the new lot**: TECHM's calls and puts of 25 to 27 November | **silent** |
| Cash and future, case A or B | each leg right on its own, the two on different scales (TECHM 859.50 against 1,714.90), so the pair's sizes and its sum mean nothing | **silent** |
| Any F&O leg, case D | right prices, **20 times the contract** for BOSCHLTD: 500, not 25 | **silent** on candles; per second the event `lot_disagreement` |
| The same per second, TECHM | right prices, twice the contract: 1,200, not 600 | `lot_disagreement` |
| **Held to expiry**, case A | **settled against the adjusted cash.** TECHM's November future was sold at 1,779.10 and settled at 892.50; per second it settled at 1,785.00. BAJFINANCE's: 9,180.95 and 920.64. CONCOR's 780 put settled at 176.59 with the future at 752.85 | **silent** |
| **Held overnight across the step**, candles | **the fall is booked as a price move.** BOSCHLTD's future 56,050.00 to 2,800.00 (21 to 22 December); RELIANCE's 2,658.40 to 1,333.05; TECHM's 960 call 28.15 to 12.60 | **silent** |
| Held overnight across the split, per second | the same, cash and future: BOSCHLTD 56,620 to 2,780, TECHM 1,830.50 to 905.20 | `lot_disagreement` before it only |

**Does the result say anything?** No label of any run names a split, and its totals are known and look normal.

**What follows without having been run:**
- A range breakout or a stop that reads the 09:15 candle of a case B future sees both scales in one candle.
- An IV worked out for a case C option is about twice too high.
- Open interest summed over a doubled chain counts each such option twice.
- A stop in points of the underlying works on the adjusted scale. Since release 1.8.0 that holds for a strategy of futures alone too (ENG-19), whose stop on the underlying was never judged before.
- A strategy of futures alone, held to its expiry on candles, had an unknown result on 1.7.0. Since 1.8.0 it settles at the stock's cash candle (ENG-21), so in case A it is settled against the adjusted cash, as the pairs of the table were.

**What is right:** a strategy that trades only the cash, on candles, except across a step such as BOSCHLTD's; and any run whose every contract was listed after the split.

## 3. The options

1. **A table of splits** (stock, first day, ratio), proposed by the app when NSE changes a living contract's lot and verified by the operator; a stock run then leaves out, named, each day before a split on which it would trade a contract from before it, and closes no position across one. **Recommended:** it refuses and never guesses (rule 5), changes no right result, and works per second and on candles.
2. **Put the data right when read:** cash back to the prices of its day, a renamed strike and its double removed, the lot of the day. The better result, and the larger change. Only worth it if stocks are to be tested before September 2026.
3. **Take each day's lot from NSE's day files** instead of one lot for a contract. Small, and it cures the 2 and the 20 times, but nothing else.
4. **Download a stock again after its split.** Not enough: option prices are never adjusted.
5. **A label only,** on any stock run that holds such a day. The least: the numbers stay wrong.

**Until then,** leave out by hand: TECHM before 30 November and BOSCHLTD before 23 December 2026, for futures and options, and no position held across those days. `W_NOT_BACKTESTABLE` does not cover them. Live can run both, stock options since today's rows.

## 4. How it was measured

- **The splits** were found by a script over the files: each stock's day candle against its nearest future's last minute, every twentieth session and each one from August 2026, then halving the gap. NSE's day lots (`lot_days`) gave the lots.
- **The runs** went through the app's API with E8's documents ([method](e8-run-kinds.md#1-how-it-was-measured)): one share against one future; an ATM call and put sold with a 75% stop; the same with strikes near ₹30; and the overnight forms, with no stop. ₹3,00,000 of capital, brokerage plan 1, `next_bar_open` with 5 paise on candles, `next_touch` with 1 s per second. 13 ran and 4 were refused.
- **On the throwaway copy** RELIANCE was given a lot of 250, CONCOR 1,000 and BAJFINANCE 125. They serve only to let the runs start.
- **Ranges:** TECHM 2026-11-20 to 12-02, BOSCHLTD 2026-12-16 or 17 to 12-23, RELIANCE 2024-10-23 to 10-31, CONCOR 2025-06-23 to 07-02, BAJFINANCE seven sessions between 2025-05-27 and 06-17.

## 5. Not checked

- **Hybrid runs,** where the scale could also change as the run moves from candles to seconds.
- **Margin** on such days, sweeps, and the option simulator.
- **BOSCHLTD's options after 21 December:** no stock's option chain is written for the 22nd and 23rd yet.
- **The rule of cases A to D** rests on the six contracts named, not on every split.

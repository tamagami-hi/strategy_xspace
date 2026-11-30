# Fifteen exits for the spike credit spreads, on the test stack, 2026-11-30

**The question.** The operator asked which stop and trailing exit work best for the spike strategy, the Fibonacci exits against a rupee ladder, with one entry a day, no re-entry and no target (SPEC-12), and Q-79 asks which stop loss to keep.

**How it ran.**
- **Where:** on the test stack (DEP-10) at `0.1.1-dev.1128.gb2e57012a`, the build deployed live the same evening.
- **The study:** [`exit-matrix-study.py`](exit-matrix-study.py), run by `ssp_test.sh drive ... study exit-matrix-study.py submit`, then `collect`.
- **Results:** [`exit-matrix-results.json`](exit-matrix-results.json).
- **Strategies:** NIFTY and SENSEX, put and call credit, each with 15 exits, 60 runs.
- **Range and fills:** 2026-09-01 to 2026-11-27, per second, `next_touch` 1 s after the decision, capital ₹5,00,000, brokerage plan 1.
- **Spreads:** sell the ATM option, buy the fourth strike further out, one lot.
- **Entry:** `spike("atm_iv", 5m, 10, 5m).up >= k` (k 2 on NIFTY, 1.5 on SENSEX) with the spot below (put) or above (call) its level 15 minutes earlier, between 09:20 and 15:00; exit at 15:15 if nothing else fires.
- **Figures:** net rupees after charges, from charge rows live has not verified.

**The test stack matches live.** For the exits both ran, its totals equal the runs in the operator's account to the rupee: held −57,957, the rupee ladder −12,421, the 55-minute line −35,439.

## The exits

| Key | Exit |
| --- | --- |
| held | none; 15:15 |
| rupee | overall stop −₹1,000 MTM; at +₹1,000 the stop moves to +₹500, then up ₹500 for each further ₹500 |
| stop1000 | overall stop −₹1,000 MTM alone |
| fib55 | `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)` |
| ladder101 / 102 / 103 | `straddle("atm") crosses_above f * first_known(ema(…, 5340), ema(…, 3300), ema(…, 2040), ema(…, 1260), ema(…, 780), ema(…, 480))` at f = 1.01, 1.02, 1.03 (D48) |
| spread_gt105 / gt110 | `combined_premium > f * first_known(…)` of the spread's own value, f = 1.05, 1.10 |
| spread_x105 | the same, `crosses_above` at 1.05 |
| ladder102_stop1000 | ladder102 and the −₹1,000 stop |
| ladder102_prem50 | ladder102 and an overall stop at 50% of the premium taken in |
| prem25 / 50 / 100 | an overall stop at that share of the premium alone |

## Net rupees, 2026-09-01 to 2026-11-27

| Exit | NIFTY put | NIFTY call | SENSEX put | SENSEX call | Total | Puts |
| --- | --- | --- | --- | --- | --- | --- |
| held | −3,823 | −33,508 | −6,080 | −14,546 | −57,957 | −9,903 |
| rupee | −1,433 | −8,581 | +4,135 | −6,542 | −12,421 | +2,702 |
| stop1000 | +2,736 | −16,718 | +6,265 | −4,633 | −12,350 | +9,001 |
| fib55 | +10,093 | −25,878 | +1,717 | −21,371 | −35,439 | +11,810 |
| ladder101 | +5,119 | −20,074 | +2,284 | −18,001 | −30,672 | +7,403 |
| ladder102 | +12,569 | −26,235 | +2,693 | −16,936 | −27,909 | +15,262 |
| ladder103 | +7,526 | −33,826 | +6,207 | −15,609 | −35,702 | +13,733 |
| spread_gt105 | −3,764 | −9,982 | −1,906 | −8,342 | −23,994 | −5,670 |
| spread_gt110 | +2,305 | −8,062 | −2,490 | −4,473 | −12,720 | −185 |
| spread_x105 | −4,325 | −8,917 | −1,767 | −8,334 | −23,343 | −6,092 |
| **ladder102_stop1000** | **+12,974** | −22,597 | **+3,419** | −11,878 | −18,082 | **+16,393** |
| **ladder102_prem50** | **+18,780** | −26,679 | **+4,146** | −12,142 | −15,895 | **+22,926** |
| prem25 | −40 | −15,292 | −48 | −9,191 | −24,571 | −88 |
| prem50 | +2,951 | −25,582 | +2,680 | −8,057 | −28,008 | +5,631 |
| prem100 | −1,770 | −29,349 | +401 | −9,411 | −40,129 | −1,369 |

The put books, closer:

| Exit | Book | Trades | Won | Worst | Best | Max drawdown | How they ended |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ladder102_prem50 | NIFTY put | 46 | 23 | −2,781 | +3,134 | 4,564 | 32 ladder, 2 stop, 12 at 15:15 |
| ladder102_prem50 | SENSEX put | 45 | 20 | −1,674 | +2,898 | 6,704 | 33 ladder, 3 stop, 9 at 15:15 |
| ladder102_stop1000 | NIFTY put | 46 | 20 | −1,150 | +3,134 | 3,968 | 27 ladder, 12 stop, 7 at 15:15 |
| ladder102_stop1000 | SENSEX put | 45 | 19 | −1,211 | +2,898 | 6,177 | 30 ladder, 9 stop, 6 at 15:15 |
| ladder102 | NIFTY put | 46 | 23 | −8,197 | +3,134 | 10,775 | 32 ladder, 14 at 15:15 |
| ladder102 | SENSEX put | 45 | 21 | −3,517 | +2,898 | 9,852 | 35 ladder, 10 at 15:15 |
| rupee | NIFTY put | 46 | 22 | −1,268 | +3,378 | 7,812 | 41 stop or lock, 5 at 15:15 |
| rupee | SENSEX put | 45 | 26 | −1,271 | +2,698 | 5,592 | 33 stop or lock, 12 at 15:15 |

## Reading it

1. **The Fibonacci ladder with a stop is the best put exit tested.** ladder102 with the −₹1,000 stop made +₹16,393 over both put books. Its worst trade was −₹1,211, and its drawdowns were the smallest of the ladders (₹3,968 and ₹6,177). With a 50% premium stop it made more, +₹22,926, but its worst trade was −₹2,781. The ladder alone made +₹15,262, but kept the −₹8,197 day that the stop cuts.
2. **The `first_known` ladder beats the fixed 55-minute line and the time-window ladder.** At 1.02 it made +12,569 on NIFTY put, against +10,093 for the 55-minute line and +11,450 for the time-window ladder in the operator's account. 1.02 is the best of the three factors on NIFTY put, but 1.03 is the best on SENSEX put (+6,207), so the factor is not settled.
3. **The call credits lose under every exit.** The least bad is the spread at 1.10 (−₹12,535 over both call books), then the rupee ladder (−₹15,123). The call side's entry, not its exit, is what loses: selling the call after a 15-minute rise and an IV spike has been a losing trade in this spell.
4. **The spread's own ladder does not help a put.** At 1.05 and 1.10, `>` or `crosses_above`, it trails the straddle ladder on every put book. It caps the worst trade near −₹2,500, which only the stops beat.
5. **A premium stop alone is weak.** 25% stops out the winners (−₹88 on the puts), and 100% barely acts.
6. **Caveats.**
   - This is one spell of 60 sessions, about 45 trades a book.
   - Fifteen exits on the same trades means the best one is flattered by the choice.
   - On 2026-11-29 the spike entries did no better than random entry, so this compares exits, not an edge.
   - Before money rides on it: random-entry nulls with the chosen exit, and the months before September, once the archive holds them.

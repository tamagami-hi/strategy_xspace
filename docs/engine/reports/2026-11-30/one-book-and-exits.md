# One book and Fibonacci exits for the spike credit spreads, 2026-11-30

Two tests the operator asked for ("Run both tests"), run on `beonedge` at 0.1.1-dev.1075 against [the spike score's report](../2026-11-29/spike-tests.md) of the day before:
1. **One book:** can one algorithm choose a put or a call credit after a spike, and beat random entry?
2. **Exits:** does a trailing exit on Fibonacci-length averages of the ATM straddle help?

Every figure is net P&L per spread, one lot, brokerage excluded, `next_touch` fills 1 s after the decision. The range is 2026-10-12 to 2026-11-27, the 33 days the spike score can trade. Nothing on the VPS changed: the new strategies and sweeps are TEST ones in the operator's account, and the scripts only read through the API.

**How the scripts ran:** as on 2026-11-29, Playwright functions run in a signed-in browser session against the live API (`one-book.js`, `exits-create.js`, `exits-analysis.js`). The exit test's sweep ids are in `exits-sweeps.json`.

## 1. One book

**The data:** the spike trades of the 2026-11-29 sweeps (k = 2 to 5) and the random-entry null cells (each spread entered at every 5-minute mark), read again.

**The test:** as before, each book's spreads against random spreads of the same side at the same 5-minute slot on days of the same DTE. There are 9,999 draws, seed 20261130, and p is one-sided (the book's mean at or above the draws'). "Later" is 16 to 27 Nov, the last two weeks.

**The books** (one spread a day at most, since every spread is held to 15:15):
- **put only:** the 2026-11-29 put credit, a spike with the spot down over 15 minutes.
- **call only:** the call credit, a spike with the spot up.
- **both sides:** the day's first spike of either kind, on the side its spot direction picks. This is the one algorithm the operator described.
- **put on every spike:** a put credit whatever the spot did. On a spot-up spike the put's figure is the null put cell at that day and slot, within 2.5 minutes of the spike.
- **no expiry:** the same book without DTE 0 days.

**NIFTY at k = 3:**

| Book | Spreads | Mean | Random | Excess | p | Earlier: excess | Later: excess |
| --- | --- | --- | --- | --- | --- | --- | --- |
| put only | 24 | +₹669 | +₹427 | +₹242 | 0.33 | +₹392 | −₹209 |
| put only, no expiry | 18 | +₹421 | +₹462 | −₹40 | 0.55 | +₹102 | −₹410 |
| call only | 18 | −₹582 | −₹649 | +₹66 | 0.47 | −₹551 | +₹1,302 |
| both sides | 29 | +₹213 | +₹139 | +₹74 | 0.44 | −₹62 | +₹433 |
| both sides, no expiry | 22 | +₹215 | +₹300 | −₹84 | 0.60 | ₹0 | −₹311 |
| put on every spike | 29 | +₹556 | +₹356 | +₹200 | 0.35 | +₹501 | −₹589 |
| put on every spike, no expiry | 22 | +₹448 | +₹359 | +₹89 | 0.42 | +₹269 | −₹392 |

**Across k = 2 to 5 and both indices:**
- **NIFTY:** no book with 8 or more spreads has p below 0.2.
- **The lowest p values** are on 5 spreads: NIFTY put only at k = 5 (0.091) and both sides without expiry at k = 5 (0.097).
- **SENSEX:** every book's p is 0.12 or more, and both sides lose at k = 2 to 4.

**What it shows:**
- **The one-book algorithm is random entry.** At k = 3 it made +₹213 a spread against +₹139 for random spreads on the same sides, p 0.44.
- **Leaving out expiry days made the put side worse,** not better. In these weeks the profitable put spikes were on expiry days, against what the IV study of 2026-11-29 suggested.
- **No edge seen in the earlier weeks held in the later two.** The earlier weeks' best books ("put on every spike" +₹501, "put only" +₹392) fell to −₹589 and −₹209. The call side turned the other way, from −₹551 to +₹1,302.
- **A sign that flips between halves is noise.** With 5 to 9 spreads a half, that is what to expect.

## 2. Exits on Fibonacci averages

**The setup:** six TEST strategies and grid sweeps (`exits-create.js`). All are NIFTY put credits (sell the ATM PE, buy OTM4), one entry a day, out by 15:15 at the latest.

| Exit | What it does | Swept |
| --- | --- | --- |
| trail | `straddle("atm") crosses_above 1.02 * ema(straddle("atm"), param("n"))` | n = 480, 780, 1,260, 2,040, 3,300, 5,340 s (8, 13, 21, 34, 55, 89 minutes) |
| tier | the 55-minute line, or the 13-minute line once `mtm >= param("lock")` | lock = ₹500, ₹1,000, ₹2,000 |
| stop | an overall stop at `sl`% of the premium taken in, no exit condition | sl = 50, 100 |

**Why `crosses_above`:** right after a spike the straddle already stands above its average, so `straddle > ema` would exit in the first second. A crossing needs the straddle to fall below the line and come back up through it.

**The entries:**
- **spike:** the 2026-11-29 put credit at k = 3 (spike with the spot down), whose 24 spreads every arm reproduces exactly.
- **random:** the same spread at every 15-minute mark from 09:20 to 14:50, 735 spreads an arm.

Each spread is paired with the same entry held to 15:15 from the 2026-11-29 runs, so the change is the exit's alone; all 288 runs paired. "Helps the spike more" draws, for each spike spread, the change on random spreads at its 15-minute slot and DTE (9,999 draws, seed 20261130).

**The spike put credit, 24 spreads** (held to 15:15: mean +₹669, SD ₹2,273, worst −₹4,910, 17 won):

| Exit | Mean | SD | Worst | Won | Exited early | Change | Random's change | p |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| trail 8 min | +₹280 | ₹919 | −₹958 | 12 | 22 | −₹389 | −₹222 | 0.63 |
| trail 13 min | +₹333 | ₹882 | −₹907 | 15 | 21 | −₹336 | −₹192 | 0.60 |
| trail 21 min | +₹347 | ₹901 | −₹907 | 13 | 21 | −₹321 | −₹124 | 0.67 |
| trail 34 min | +₹442 | ₹1,106 | −₹1,083 | 13 | 21 | −₹227 | −₹116 | 0.59 |
| **trail 55 min** | **+₹731** | **₹1,244** | **−₹1,083** | 15 | 20 | **+₹62** | −₹6 | 0.38 |
| trail 89 min | +₹481 | ₹1,779 | −₹4,910 | 14 | 14 | −₹188 | −₹120 | 0.66 |
| tier, lock ₹500 | +₹637 | ₹1,103 | −₹1,083 | 15 | 21 | −₹32 | −₹21 | 0.49 |
| tier, lock ₹1,000 | +₹642 | ₹1,103 | −₹1,083 | 15 | 21 | −₹26 | −₹21 | 0.49 |
| tier, lock ₹2,000 | +₹707 | ₹1,173 | −₹1,083 | 15 | 21 | +₹38 | −₹36 | 0.37 |
| stop 50% | +₹767 | ₹1,994 | −₹2,312 | 16 | 3 | +₹99 | −₹211 | 0.21 |
| stop 100% | +₹738 | ₹2,117 | −₹3,444 | 17 | 1 | +₹69 | +₹44 | 0.43 |

**Later two weeks (6 spreads):** held, +₹287; the 55-minute line, +₹282; the tier at ₹2,000, +₹325; stop 50%, +₹287 (it never fired).

**What it shows:**
1. **The trailing lines tame the losses.** Every line up to 55 minutes cut the worst spread from −₹4,910 to about −₹1,000, and the spread of outcomes by half or more.
   - The 55-minute line cut the SD from ₹2,273 to ₹1,244. Telling an edge from noise then needs about (2,273 / 1,244)² ≈ 3.3 times fewer spreads.
   - No line adds a round trip: it replaces the 15:15 exit.
2. **The short lines cost profit.** The 8- to 34-minute lines exit 21 or 22 of 24 spreads early and cut the winners, ₹230 to ₹390 a spread.
3. **The 55-minute line kept the mean (+₹62) at half the risk.** The tier at ₹2,000 behaved alike.
4. **The 89-minute line stays unknown until 10:44.** The spreads entered before then had no exit, and its worst is the held trade's.
5. **A plain premium stop kept the mean but not the risk.** At 50% it fired 3 times; its SD stayed near ₹2,000 and its worst at −₹2,312.
6. **None of it is the spike's.** No exit helped the spike's entries more than random ones (p 0.21 to 0.67). On random put credits the 55-minute line was neutral too (−₹6): a risk control for any put credit in these weeks, not evidence for the signal.

## 3. Reading the two together

- **Still no edge in the entry.** The spike entries, one-sided or as one book, are within noise of random entries at the same time and DTE. A put credit simply paid in these weeks.
- **One exit is worth keeping.** The 55-minute trailing line on the ATM straddle (n = 3,300 s), or its tiered form, cut the worst spread from −₹4,910 to −₹1,083 and kept the mean. It is the exit to build the one-book strategy with.
- **What it does not show:** 33 days, one spell, 24 spike spreads. 11 exit settings were tried on them, so the 55-minute line's +₹62 is within what the best of 11 shows by chance. Its risk reduction was large and appeared on random entries too, so that part is more trustworthy than its mean.

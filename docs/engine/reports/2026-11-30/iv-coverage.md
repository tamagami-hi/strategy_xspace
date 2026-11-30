# Does the IV spike score catch the straddle rule's spikes? 2026-11-30

**The question.** The operator's own rule watches the ATM straddle's premium. A spike is the straddle at least 5% above its lowest of the last 15 minutes, closing above its VWAP. The operator also liked the spike score on ATM IV (SPEC-9), and asked that a strategy using IV, not the straddle premium, should miss none of the rule's signals and opportunities.

**The data:** `beonedge` at 0.1.1-dev.1075, read-only.
- **The rule:** worked from the replay's own series (`straddle-rule.js`): `atm_straddle`, `atm_straddle_vwap` (SPEC-8's formula) and `spot`, at each minute's close. The days are 12 Oct to 27 Nov 2026; 20 Oct, 10 Nov and 24 Nov have no replay, being holidays or no data.
- **The rule's signals** are rising edges from 09:20 to 15:00, at rises of 3%, 5% and 8% (`straddle-rule-events.json`).
- **The IV score:** SPEC-9's spike score, worked at minute resolution from the per-minute market table inside `ssp-worker` (`iv-coverage.py`), as the 2026-11-29 IV study did. Its edges come from 09:19 to 15:00, over windows of 5, 10 and 15 minutes and thresholds k of 1.5 to 3. The score on the ATM straddle itself is worked beside it for comparison.
- **Caught:** an IV signal from 10 minutes before the rule's signal to 5 minutes after it. "By then" counts only those at or before the rule's minute.
- **What followed:** the ATM straddle's change over the next 15 and 30 minutes, against the same minute on every other day. A fall larger than at random moments is the premium seller's opportunity.
- **The days scored:** the score needs 20 complete earlier sessions, so it covers 33 NIFTY and 32 SENSEX days. The rule's signals on those days are counted, which leaves 26 NIFTY and 24 SENSEX signals at 5%.

## NIFTY: 26 rule signals at 5%, on 13 days

| IV setting | IV signals | 5% caught | By then | 3% caught (of 69) | 8% caught (of 14) | Straddle over 15 min after its signals |
| --- | --- | --- | --- | --- | --- | --- |
| 15 min, k 3 (tested 2026-11-29) | 61 | 12 | 12 | 16 | 6 | −1.43% vs −1.30% |
| 10 min, k 2 | 169 | 21 | 20 | 34 | 11 | −2.78% vs −1.20% |
| **5 min, k 2** | 238 | **24** | **23** | 45 | 13 | −2.43% vs −1.21% |
| 5 min, k 1.5 | 422 | 25 | 23 | 53 | 13 | −2.20% vs −1.19% |
| straddle score, 15 min, k 2 | 110 | 21 | 18 | 36 | 12 | −2.01% vs −1.16% |

**What the 15-minute k = 3 score missed was worth having.** The 14 rule signals it missed were followed by a straddle fall of 2.25% in 15 minutes (random moments: 1.48%) and 4.91% in 30 (random: 2.29%). That is more than after the 11 it caught (3.85% in 30 minutes, against 2.14%).

## SENSEX: 24 rule signals at 5%, on 12 days

| IV setting | IV signals | 5% caught | By then | 3% caught (of 63) | 8% caught (of 8) | Straddle over 15 min after its signals |
| --- | --- | --- | --- | --- | --- | --- |
| 15 min, k 3 | 44 | 13 | 11 | 21 | 5 | −2.61% vs −1.23% |
| 10 min, k 2 | 180 | 16 | 15 | 40 | 7 | −2.90% vs −1.26% |
| 5 min, k 2 | 211 | 15 | 15 | 42 | 5 | −2.67% vs −1.21% |
| **5 min, k 1.5** | 439 | **22** | **20** | 55 | 8 | −2.52% vs −1.20% |

**SENSEX needs the lower threshold.** At k = 2 the 9 missed signals were followed by a fall of 8.62% in 30 minutes (random: 2.92%). At k = 1.5, 22 of 24 are caught.

## Reading it

1. **IV alone can catch the straddle rule's spikes, but not at the setting tested.** The 15-minute, k = 3 score caught fewer than half of them, and the ones it missed were real opportunities.
2. **A short window does it.** A 5-minute IV window catches 24 of 26 NIFTY spikes at k = 2 and 22 of 24 SENSEX spikes at k = 1.5, nearly all at or before the rule's own minute. In the expression language, `spike("atm_iv", 5m, 20, 5m).up >= param("k")`, with k about 2 for NIFTY and 1.5 for SENSEX.
3. **The cost is many more signals.** About 7 a day on NIFTY at 5 minutes and k = 2, against fewer than one a day for the rule.
   - After IV signals the straddle still fell about twice as much as at random moments, so the extra signals are not empty.
   - A strategy should take the first one a day, or add the spot direction and the trailing exit, rather than trade them all.
4. **Not yet known: whether these signals pay as spreads.** On 2026-11-29 the spike entries were no better than random entry for a put or a call credit. The operator emptied their account on 2026-11-30, the random-entry sweeps with it, so the spread test of these settings waits for the fresh test after the deploy.
5. **The usual caveats:** one spell of 32 to 33 days, minute resolution, and 14 settings compared on the same days.

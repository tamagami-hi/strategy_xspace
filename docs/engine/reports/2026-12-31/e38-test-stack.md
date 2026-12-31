# The profit split by the market's clock on real runs (E38 T3, 2026-12-31)

**Result: it holds.** On NIFTY only the border between time decay and volatility moved, and less stays unexplained over nights; every other index is the same to the paisa.

- **Where:** `beonedge`'s test stack, `1.12.1-dev.2723.g614cd3eaa`, 2026-12-31 from 21:09 to 21:20 IST. Before it, `1.12.1-dev.2720.g5912e1a74`.
- **How:** the splits of finished runs worked out again through the app's API, each day beside the split stored before. Three kinds of NIFTY run on minute candles, August 2019 to December 2023 and January 2025 to July 2026: an ATM straddle by day, a far strangle by day, a straddle held over the night.

## 1. NIFTY: six runs, 3,015 days known before and now

| Asked | Found |
| --- | --- |
| Profit, delta, gamma, the prices filled at, the unread part | the same on all 3,015 days |
| The parts and the residual add to the profit | exactly, on every day |
| Expiry days of runs by day (330) | unchanged, as decided (ANA-45) |
| The volatility part with 1 to 4 days left and over nights | nearer to nothing in every group, as in the trial before the build |
| The unexplained part over nights | smaller in every group |
| Days lost behind a trade that never closed (NSE's outage of 2021-02-24) | 1,396 of two runs are known again; the days without a trade are no longer listed |

- **Beside the trial** the time part differs by 2 to 7 in 100, counted year by year: the trial's clock also learned from most of 2018, for which the test stack's tables hold no index hours and no holidays before October. Over a group the two agree.
- **Three days stay unknown,** each with its cause: the profit itself, or no complete read.

## 2. Other indices: four runs, 4,008 days

BANKNIFTY (three runs) and BANKEX (one), worked out on the same data by the old way of counting and by the new version: every part of every day is the same, and each day says it was told by the calendar. Days of 2024 and from September 2026 were left out of this comparison.

Splits stored on 2026-12-25 differ from today's on 73 days of three of these runs. That is not this change: since then the volatility of candle days is always the app's own, and one chain file was written anew.

## 3. The page

| Split | Says |
| --- | --- |
| NIFTY, made again | time is counted by how much NIFTY usually moves, and on how many days it goes by the calendar |
| NIFTY, stored before | it was counted by the calendar alone, with a button to work it out again |
| BANKNIFTY, stored before or made again | time is counted by the calendar; made again is not offered for the clock |

The first six took 85 to 96 s together, in the queue after a start's market scan.

**Found on the way, older than this change:** for a run that closes its trades the same day, "Direction held" and "Movement held" draw nothing. Each day has one value between gaps, where time decay and volatility end at zero.

# Release 1.9.0's splits and bonuses on real data (E31 T28, 2026-12-24)

**Result: every check passed.** The app proposed exactly the two real cases, and once they were confirmed a run left out what they spoil, by name, and nothing else changed.

- **Where:** `beonedge`'s test stack, `1.8.1-dev.2114.gf091a3d8b` (`main` at `f091a3d8`), 2026-12-24 from 20:18 to 20:26 IST.
- **How:** 24 runs and one sweep through the app's API, ten documents run before the rows were confirmed and again after, compared file by file. Overnight is in at 15:00 and out next day at 09:20.

## 1. The proposals

NSE's 78 daily lot files of 2026-09-01 to 2026-12-23 change the lot of a living contract nine times, each time on every living contract of the stock:

| File | Stocks | Lot | Proposed |
| --- | --- | --- | --- |
| 2026-10-27 | ABCAPITAL, AUBANK, CUMMINSIND, LAURUSLABS, OFSS, SOLARINDS, ZYDUSLIFE | halved | no: a split never lowers a lot |
| 2026-11-27 | TECHM | 600 to 1,200 | 2 for 1, first day 2026-11-30 |
| 2026-12-22 | BOSCHLTD | 25 to 500 | 20 for 1, first day 2026-12-23 |

## 2. Confirming

- A ratio or a first day that is not the row's answers `409 conflict` with the row as it is; no kind answers `400`. Four such tries left both rows unconfirmed.
- TECHM was confirmed as a bonus and BOSCHLTD as a split. **Each confirmation takes about 16 s,** while the catalogue is rebuilt.

## 3. What a run does

| Run | Before confirming | After |
| --- | --- | --- |
| TECHM future overnight and ATM straddle, on candles | the row named as proposed, nothing left out | the 5 days before 2026-11-30 left out, "TECHM: before its 1:1 bonus of 2026-11-30; its shares, futures and options are on two price scales" |
| BOSCHLTD future overnight, per second and on candles | the same | the 5 days before 2026-12-23 left out |
| TECHM's shares overnight, on candles and per second | the fall booked as a price move | every day kept; the position of 11-27 to 11-30 alone left out, "held across a split or bonus" |
| BOSCHLTD's shares overnight | the same | on candles the position of 12-21 to 12-22 left out, where our files step; per second the one of 12-22 to 12-23, where the archive steps |
| TECHM's shares, reading the future | not run | left out as a future's days are |
| a sweep of the straddle, two trials | not run | both leave out the same 5 days |

- **Every trade kept is the one it was before,** in every field.
- **NIFTY and RELIANCE, two runs each:** 204 of 240 files have the same bytes, and the other 36, all of analyses, differ only in ids, seeds, folders, times and the hash that follows from them.
- **A run wholly before a split** is accepted and finishes with nothing to trade.
- One TECHM future held to its November expiry settles at 888.75 where release 1.7.0 gave 892.50: that is release 1.8.0's rule for a strategy of futures alone (ENG-21), and it is one of the days now left out.

## 4. What was not checked

The pages, a walk-forward, a hold-out, a hybrid run and a replay across a split, a row edited or removed, and stops or re-entries over one. Each has its tests.

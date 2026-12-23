# E2 T3: three strategies written once, run on both data types (2026-12-23)

**Result: the one form is proven.** Each of the three strategies, written once with its lengths as durations (SPEC-24), gives the same trades, fills and metrics as the two documents it replaces: the per-second one on per-second data and the candle one on 1-minute candles. All nine pairs of runs are identical.

**What this records:** [E2](../../../plans/next/board/e2-one-strategy.md)'s T3. The strategies are `held3`, lock 50 and trail 50/75, all NIFTY and intraday. Until now each needed two documents, because a length counted samples: seconds in a per-second run, 15 s frames in a candle run.

## 1. What differs between the documents

Nothing but the ways of writing a length and "the sample before":

| | one form | per second | candles |
|---|---|---|---|
| the six EMA lengths | `89m`, `55m`, `34m`, `21m`, `13m`, `8m` | 5340, 3300, 2040, 1260, 780, 480 | 356, 220, 136, 84, 52, 32 |
| the seven holds, `last_when(…, 1, w)` | `1s` | `1s` | `15s` |
| the leg's premium one sample before (lock 50 and trail 50/75 only) | `premium[1]` | `ago(…premium, 1s)` | `premium[1]` |

The app validates all nine documents.

## 2. How it was run

- **Engine:** release 1.6.0 on the test stack, 18 runs queued through its own API on 2026-12-23, at most three at a time.
- **Per second:** 2026-09-01 to 2026-12-14, `next_touch` with a fill delay of 1 s.
- **Candles:** `1m` bars, `next_bar_open`, the adverse path, 5 paise of slippage and `black76_frames` IV, over two ranges: 2022-04-08 to 2025-12-31, and 2026-01-01 to 2026-12-02.
- **All runs:** ₹80,000 of capital, the same brokerage plan, untrusted days left out.
- **Compared:** the API's trade list and fill list, row by row in order and on every field, and every metric of the base view. A trade has 31 fields, among them its times, prices, exit reason, charges and net P&L.

## 3. The answer

Each pair is the one form against the document it replaces. The counts are the same for all three strategies, because they share their entries and take one position a day; their exits and results differ.

| data | range | days traded | trades equal | fills equal | metrics that differ |
|---|---|---:|---:|---:|---:|
| per second | Sep to Dec 2026 | 54 | 108 of 108 | 216 of 216 | 0 of 77 |
| candles | 2022 to 2025 | 899 | 1,798 of 1,798 | 3,602 of 3,602 | 0 of 77 |
| candles | 2026 | 215 | 430 of 430 | 860 of 860 | 0 of 77 |

**The control:** lock 50's one form set against `held3`'s old document, a pair that must differ, is seen to differ in every range.

| data | trades that differ | fills that differ | metrics that differ |
|---|---:|---:|---:|
| per second | 14 of 108 | 14 of 216 | 60 of 77 |
| candles, 2022 to 2025 | 150 of 1,798 | 150 of 3,602 | 55 of 77 |
| candles, 2026 | 58 of 430 | 58 of 860 | 60 of 77 |

## 4. What it does not say

- **Not that the two data types agree.** A candle run and a per-second run of one document still differ, as their data does. Each was compared with its own kind only.
- **Not that the strategies are good.** This is a test of the form, not of the trading.
- **Only these expressions.** It covers `ema` with a duration, `last_when` with a window under 15 s and `[1]`. The other functions that take a duration are held by SPEC-24's own tests.

## 5. Next

The three one-form documents replace the six older ones. Saving them in the operator's account on the live stack is E2 T8.

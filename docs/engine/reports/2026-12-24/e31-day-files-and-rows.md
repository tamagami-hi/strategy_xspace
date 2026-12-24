# E31: the stocks' day files, the daily bars and live's stock option rows (2026-12-24)

**Result: all three are done.** The stocks' minute files run to 23 December. No impossible daily bar is left, and no other bar was lost or changed. Live holds the same stock option rows as the test stack, so stock options can be backtested there (E30 T2).

**What this records:** work on `beonedge` after the close, from 15:47 to 16:47 IST, while the FYERS queue's download went on. The live stack is release 1.7.0; nothing was deployed or restarted. Every script ran at niceness 10 under a limit of 2 GiB of address space, one larger step at a time, and every reading showed at least 8.3 GB available. The small runs of [the split check](stock-splits.md) went on the test stack beside the rebuild of the daily bars.

## 1. The stocks' minute files, 3 to 23 December

```bash
python3 -m tools.fyers frames --stage 3 --from 2026-12-03 --to 2026-12-23   # under _state/topup-frames.lock
```

- **15 day files written** in 11 min 21 s, every session of the range. The step's memory peaked at 1.53 GiB; before `b9e76588` it had passed 4.7 GB and was still growing.
- **Each session is whole.** NIFTY, SENSEX and RELIANCE each hold 375 minutes, 09:15 to 15:29, on 3 and 4 December, and 385, to 15:39, on each session from the 7th. The six days without a file are weekends. The files list 2,972 to 3,009 instruments a day.
- **The code:** `tools/fyers` as of `10cf6737` wrote the minute files. `07d1604b`, which also keeps two checkpoint keys apart when their hashes clash, was shipped before the daily bars and is what the server holds now.

**Still missing: the stocks' option chains of 22 and 23 December,** for all 218 stocks. Stage 4 wrote its day files on 23 December, before the cash candles of those days were there, and a chain needs its spot. Writing them now asks FYERS for nothing:

```bash
python3 -m tools.fyers frames --stage 4 --from 2026-12-22 --to 2026-12-23   # not run
```

## 2. The daily bars (SRC-23)

Impossible bars, such as a high below the open, stood in the year files of 2017 to 2026 and in none before. `python3 -m tools.fyers days --year <year>` was run for each of the ten, one process a year, with a peak of 1.55 GiB.

| Year | Stocks | Indices |
| --- | --- | --- |
| 2017 | 6 | |
| 2018 | 132 | 18 |
| 2019 | 33 | |
| 2020 | 26 | |
| 2021 | 12 | |
| 2022 | 15 | |
| 2023 | 54 | 1 |
| 2024 | 5 | |
| 2025 | 18 | |
| 2026 | 43 | |
| **All** | **344** | **19** |

- **Compared bar by bar** with a copy taken before: the 363 are gone and none is left. No other bar went and none changed. 47,558 bars were added, all of them on December's 15 sessions. 195 of the 2,065 files were rewritten and 1,870 are the same bytes.
- **Each is named** in `_state/frames/e31-days.log`: 367 lines, the 363 and 4 more on December days that had no daily bar before. For example:
  - `NSE:RAJTV-EQ 2017-12-12`: open 62.40, high 62.15;
  - `NSE:FACT-EQ 2018-03-13`: open 62.80, high 62.50;
  - `NSE:UCL-ST 2026-05-26`: open 157.50, high 155.75.
- **349 or 344:** 349 stock bars were counted on 17 December. This count finds 344 of them, and 19 of indices, which the older one may not have looked at. The difference of 5 was not traced.
- **Left as they are:** 4 stock bars of 2017 whose prices are all 0. They break none of SRC-23's rules.

## 3. The stock option rows on live (E30 T2, ENG-13)

```bash
docker exec ssp-app ssp-app admin seed-stock-options    # 16:08:31, exit 0
```

**Before:** the running release is 1.7.0, whose tag holds `e3c104c8`. Its three seed files are the test stack's, byte for byte. Live had nothing among its stock rows that the test stack lacked, no conflicting row, and no job running.

| Live's tables | Before | After |
| --- | --- | --- |
| `charge_rates`, all | 86 | 109 |
| of them `stock_option` | 0 | 19 |
| of them a stock future's delivery | 0 | 4 |
| `lot_sizes`, `stock_option` | 0 | 266, from the 2026-09-29 expiry |
| `lot_days`, `stock_option` | 7,161 | 53,937 |
| `settings` | 10 | 11 |
| Jobs | 283 | 283 |

- **The same as the test stack:** its rows for stock futures and options and live's, compared field by field but for the row's id, differ in nothing. The lot job read the stored NSE files again at 16:09:07, refused none, and removed its own mark, as it did there.
- **Afterwards:** `/health` answers `ok`, no log holds an error, and no container restarted.
- **Validation on live,** with no run queued: a RELIANCE straddle and a RELIANCE future are both `valid`. The future's catalogue entry has no reason against it from October to December, so the new delivery rows cause no tie (ENG-17).
- **What that does not show:** the straddle was `valid` before the rows too. The refusal for want of rows comes only when a run is created, and none was made on live. That a run is accepted rests on the test stack, which has the same program code and rows and ran RELIANCE's, TECHM's and BOSCHLTD's options.

**What is new on live with it:** stock options can be tested from the 29 September 2026 expiry on. Two stocks need care there, [TECHM and BOSCHLTD](stock-splits.md). A stock's net P&L stays unknown until a brokerage row for stocks is entered.

## 4. Not checked

- **The other stocks' minutes,** beyond their number a day.
- **The new days in the app's scan records:** both stacks take one scan a day for changed candle files and had used that day's at 13:31, so 22 and 23 December are scanned after midnight. A run reads the files themselves and already sees both days.

# Every raw download converted: the whole runs (E32 T7)

**On `beonedge`, 2026-12-25, 02:28 to 07:27 IST, and checked until 09:57.** The plan is [e32-raw-to-bin](../../../plans/next/board/e32-raw-to-bin.md); how the writers were tried first is in [fno-files](fno-files.md) and [left-stocks-and-coarser-files](left-stocks-and-coarser-files.md).

**The files waited in a staging folder,** `/srv/data/DATA_DOWNLOADER/OHLC_STAGING`, on the same disk as `OHLC`, while they were checked. **They are in place since 11:37 the same day,** on the operator's word ([below](#moving-them-into-place)).

**The result:**

- **Every run ended with exit 0.** 443,291 files, 31.1 GB; the wide files alone hold 6,447 million candles from 1.49 million kept answers.
- **The app reads them.** StrategySpace's own reader opened all 361,375 files of NSE and BSE, 134 million minutes, and refused none.
- **Right, by sample:** 78 files drawn at random, 1.97 million candles compared with FYERS' raw answers, none wrong.
- **The market scan hardly changes:** 73 and 75 s with the new files, 93 and 60 s before; 92 MB at most, 65 MB before.
- **Nothing is left raw but what is still downloading:** the stocks that left F&O, and 24 December of 37 F&O stocks.

## What was written

| What | Day files | Size | Dates |
| --- | --- | --- | --- |
| `1MIN/FNO/NSE` and `/BSE`, 323 and 17 names | 358,336 | 28.5 GB | 2018-10-10 to 2026-12-24 |
| `1MIN/FNO/MCX` and `1MIN/FUTURES/MCX`, 32 commodities | 81,896 | 2.6 GB | 2018-10-11 to 2026-12-23 |
| `1MIN/EQUITY/NSE`, the new listings' days | 16 | 59 MB | 2026-12-03 to 2026-12-24 |
| `3MIN`, `5MIN`, `10MIN` cash | 1,710, 268, 1,045 | 3 MB | before those stocks' minutes |
| `1MONTH` | 20 | under 1 MB | before any daily candle |

- **13 of the wide files are copies of the older ones,** which already held the same candles: FINNIFTY 2021, SENSEX 2023 and 2024, NIFTY 2026.
- **No older file held a value the new one lacks,** so none was kept in place of a new one.
- **306 older files have no new one:** NIFTY and BANKNIFTY from 2018-02-28 to 2018-10-09 (151 each) and SENSEX from 2023-07-28 to 2023-08-04 (4). All 306 were decoded: each holds only `26DECFUT`, `27JANFUT` and `27FEBFUT`, other contracts' candles under the names of futures that did not exist yet.

## The runs

From a copy of the code at `4e98ea0b` (the wide files) and `710c6176` (the others), Python 3.14.4, under `nice -n 15 ionice -c 3` and `ulimit -v 3000000` (3,500,000 for the small runs), beside the FYERS download until 06:00.

```bash
FYERS_OUT=/srv/data/DATA_DOWNLOADER/OHLC python3 -u -m tools.fyers fno \
  --from 2017-01-01 --to 2026-12-02 --part 1/4 --into /srv/data/DATA_DOWNLOADER/OHLC_STAGING
```

| Run | Processes | Each took | Peak, each |
| --- | --- | --- | --- |
| December of every NSE and BSE name, `--from 2026-12-03 --to 2026-12-24` | 4 | 6 to 8 min | 799 MB |
| MCX, `--exchange MCX --from 2018-10-11 --to 2026-12-24` | 4 | 16 to 22 min | 684 MB |
| NSE and BSE, 2017-01-01 to 2026-12-02, 1,836 name-years | 4 | 3 h 47 min to 3 h 56 min | 808 MB |
| `frames --stage 3`, December's cash | 1 | 11 min | 1,884 MB |
| `frames --step 3MIN`, `5MIN`, `10MIN`; `months` | 1 | under 72 s each | 284 MB |

The four processes used 14.0 hours of processor time together; the trials' estimate was 17.

## The app's own reader

`ssp-app check candles` of the live image, `ssp-app:1.9.0`, in a throwaway container without a network and the staging folder read-only: 361,375 files, 134,005,159 frames, none refused, 1 h 55 min, 75 MB. It counts MCX's 81,896 files as misnamed, since it knows NSE and BSE, and it does not walk `1MONTH`; those rest on the sample below and on the trials.

## A sample against the raw answers

A script that shares no code with the writers (its own reader of the bytes, and FYERS' JSON as kept) compared 78 files, drawn at random (seed 20261225) from each kind: 28 days of NSE stocks across the alphabet, 8 of stocks that left F&O, 10 of NSE's indices, 6 of SENSEX and BANKEX, 8 of BSE's stocks, 12 of MCX's wide files and 6 of its futures. Every instrument, minute, flag and value, both ways.

| Kind | Files | Candles equal | Wrong |
| --- | --- | --- | --- |
| `1MIN/FNO/NSE` | 46 | 1,361,616 | 0 |
| `1MIN/FNO/BSE` | 14 | 379,225 | 0 |
| `1MIN/FNO/MCX` | 12 | 211,743 | 0 |
| `1MIN/FUTURES/MCX` | 6 | 16,388 | 0 |
| **All** | **78** | **1,968,972**, 873,296 of them with Greeks | **0** |

- 324,470 empty places in the files are empty in the raw answers too.
- **What the raw answers hold and the files do not** is what the rules leave out, the copied candles of live futures; and, for one stock that left F&O (PFIZER, 2021-09-06), options that were downloaded after its files had been written.

18 more, picked the same way while the runs were still going, had none wrong either.

## What the scan costs

`ssp-app check scan` of the same image, 2 GB and two processors, over `OHLC` as it is and over `OHLC` with the staged folders in place, twice each. The archive was an empty folder.

| | Files listed | Time | Peak |
| --- | --- | --- | --- |
| As it is | 822,940 | 93 s, then 60 s | 65 MB |
| With the new files | 1,180,356 | 73 s, then 75 s | 92 MB |

- **What can be backtested stays the same:** the two catalogues are equal.
- **20 more sources are named as left out** (193 before, 213 after): BSE's stocks and `FOCIT` in `FNO`, "the classifier has no index row for AXISBANK" and the like. That is only a note on the admin's page, as for the indices without a row today.
- MCX's folders are not listed at all.

## What is still only raw

`unconverted --into` the staging folder, at 09:54: 48,885 answers, every one of them expected.

| Kind | Answers | Why |
| --- | --- | --- |
| Futures of the stocks that left F&O, in no `FUTURES` file | 3,260 | `frames --stage 8` waits for stage 8's download |
| The same stocks' options, in no `CHAIN` file | 43,912 | the same |
| The same stocks' options, in no `FNO` file (42 stocks, expiries of 2021) | 12,378 | downloaded after their files were written; all 12,378 belong to stocks of `left-fno.txt` |
| 24 December's options and futures of 37 F&O stocks, in no `CHAIN` or `FUTURES` file | 1,607 and 106 | stage 4 was stopped at 22:25 for stage 8; the queue's next round writes them |

The kinds overlap: an option in no `CHAIN` file can be in no `FNO` file as well. No MCX answer, no other contract of NSE or BSE, no coarser candle and no month is left.

## Not proven

- **MCX's files by the app.** Nothing in StrategySpace reads MCX yet.
- **The whole of the wide files against the raw answers.** The check is by sample; a full comparison would take days on the one disk that holds `_raw`.
- **The stocks that left F&O are not complete.** Their files hold what was downloaded when each was written. They are written again when stage 8 ends, and so are `CHAIN` and `FUTURES`, which have not been written for them at all.

## Moving them into place

**Done on 2026-12-25 from 11:37 to 13:42,** on the operator's "Yes, install", with the queue stopped as [left-stocks-and-coarser-files](left-stocks-and-coarser-files.md) says under "Swapping the queue". The renames took under a minute:

```bash
O=/srv/data/DATA_DOWNLOADER/OHLC; S=/srv/data/DATA_DOWNLOADER/OHLC_STAGING; B=/srv/data/DATA_DOWNLOADER/FNO_BEFORE_E32
mv -T $O/1MIN/FNO $B
mv -T $S/1MIN/FNO $O/1MIN/FNO
mv -T $S/1MIN/FUTURES/MCX $O/1MIN/FUTURES/MCX
mv -T $S/_state/fno $O/_state/fno
```

- The coarser steps, the months and December's cash follow that report's "Moving them into place".
- **To undo it,** the opposite renames. The older wide files stay whole in `FNO_BEFORE_E32`.
- The server's `OHLC/README.md` was written anew and went there with the files.

**What followed the renames, the same day:**

- **October 2026 of 49 NSE stocks, asked again** (`lists-again`, SRC-30): all 49 lists came whole, 7,793 contracts by 12:08. Their chains, futures and wide files of 2026 were then written again. HDFCBANK, TCS and NAM-INDIA have whole October chains.
- **`FUTURES` from 25 September to 30 November written again** by SRC-29's rule ([futures-own-candles](futures-own-candles.md)) and compared with the checked trial: 8,684 files the same, 1,029 with the 49 stocks' October future added, 98 gone, nothing else different.
- **Five more files against the raw answers,** drawn from the 49 stocks' new wide files: none wrong.
- **The new queue** started at 12:08 and goes on with the stocks that left F&O. It writes their day files as each download ends.
- **Kept for an undo,** until the operator says otherwise, under `/srv/data/DATA_DOWNLOADER`: `FNO_BEFORE_E32`, `EQUITY_BEFORE_E32`, `FUTURES_BEFORE_E32_T10` and `OCTOBER_BEFORE_E26`, the last two with a `.list` beside them.

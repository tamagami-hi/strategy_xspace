# The wide files and `unconverted`, tried on `beonedge`, 2026-12-25

**Written by the `fnofiles` track, from runs between 01:20 and 03:00 IST.** E32 tasks 1 to 3 ([the plan](../../../plans/next/board/e32-raw-to-bin.md), [the reference](../../reference/fyers-historical-data.md)). Nothing was written under `OHLC`: every trial went to a folder of its own with `--into`. The whole run is not done.

**The result:**

- **Right.** 48 day files, compared with the raw answers cell by cell by a script that shares no code with the writer: 4,651,032 candles equal, 888,394 empty places empty, none wrong.
- **Fast enough.** 67,000 to 164,000 candles a second in one process, under 870 MB. The whole of it, 6,400 million candles, is about 17 hours of one core.
- **One thing about the data that was not known.** A live future of the download holds another contract's candles until the last expiry before the download, not only until its listing, so the `FUTURES` files StrategySpace reads are wrong for about two months ([below](#live-futures-hold-other-contracts-candles)).

## What was built

- `python3 -m tools.fyers fno`: `1MIN/FNO/<exchange>/<name>/<year>/<day>.bin.zst`, every strike, every expiry and the futures of one underlying on one day, for NSE and BSE; and for MCX, with `1MIN/FUTURES/MCX` beside it.
- `python3 -m tools.fyers unconverted`: each raw answer that holds a candle and still needs a day file, by kind, with the command that writes it.

## How it was tried

Python 3.14.4 on `beonedge`, one process under `nice -n 15 ionice -c 3` and `ulimit -v 3000000`, at most two at once, beside the running download, the expiry files' run and the other track's trials (load 5 to 8 on 8 cores).

```bash
FYERS_OUT=/srv/data/DATA_DOWNLOADER/OHLC /usr/bin/time -v python3 -u -m tools.fyers fno \
  --into <trial folder> --underlying BANKNIFTY --from 2024-01-01 --to 2024-12-31
```

| Trial | Day files | MB | Candles | Writing, s | Candles a second | Peak, MB |
| --- | --- | --- | --- | --- | --- | --- |
| NIFTY 2026, to 24 December | 243 | 568 | 88.9 million | 779 | 114,000 | 866 |
| BANKNIFTY 2024 | 249 | 421 | 55.4 million | 477 | 116,000 | 636 |
| BANKNIFTY 2020 | 252 | 233 | 27.1 million | 355 | 76,000 | 630 |
| NIFTY 2018 | 55 | 28 | 4.3 million | 64 | 67,000 | 615 |
| FINNIFTY 2021 | 242 | 14 | 2.6 million | 32 | 80,000 | 229 |
| RELIANCE (NSE) 2026 | 242 | 58 | 13.2 million | 94 | 141,000 | 412 |
| ACC, which left F&O, 2018 to 2025 | 1,686 | 18 | 2.5 million | 29 | 85,000 | 197 |
| RELIANCE (BSE) 2024 to 2026 | 361 | 1 | 0.3 million | 4 | 76,000 | 175 |
| CRUDEOIL 2024 | 514 | 69 | 14.7 million | 106 | 138,000 | 452 |
| CRUDEOIL 2026 | 508 | 123 | 29.0 million | 203 | 143,000 | 631 |
| SILVERM 2026 | 508 | 93 | 25.0 million | 152 | 164,000 | 676 |
| ALUMINI 2019 to 2026, futures alone | 2,518 | 28 | 2.4 million | 34 | 70,000 | 199 |

- MCX counts both files of a day. Starting, one reading of the downloader's log, adds 40 to 60 s to each process.
- **Where the time goes:** the times fit 4.7 µs a candle and 21 ms an answer. Of the first, reading the JSON is about a quarter and compressing another. zstd level 17, the other day files', would have added about 17 µs a candle.
- **The whole run,** from the log at 01:00: 6,395 million candles in 1.17 million answers, 24% of which cross a year and are read twice, in 2,037 underlying-years. By the fit that is about 61,000 s of one process: 4.1 to 4.3 hours for each of four shares, 3.0 to 3.7 for each of five. December's shares ran more than twice as fast as the fit, their answers being the newest on the disk. At the trials' 6.2 bytes a candle it is about 40 GB. **No more than two processes were run at once,** so how four or five share the one hard disk that holds `_raw` is not measured.
- **December for every name:** `--from 2026-12-03 --to 2026-12-24` in two shares side by side, 237 NSE and BSE underlyings, 3,474 files of 221 MB and 89 million candles, took 8 min 27 s and 7 min 17 s, 801 MB at most.
- **The queue's other calls:** the left stocks `RAYMOND` (whose contracts are `NSE:RAYMOND-BE`'s) and `M&MFIN` from 2018-10-10, 1,670 files in 70 s; `GOLDPETAL` on MCX from 2018-10-11, 4,108 files in 93 s, and again to a later day, nothing written.
- **A restart** over RELIANCE 2026: nothing written, 39 s, all of it starting.

## Compared with the files that were there

- All 3,943 `FNO` files on the disk are of schema version 2, not 1, and hold the Greeks.
- In the trials 884 days had an older file. 8 came out the same, and 876 were written again: NIFTY 2018, nine days of June 2023 and 2026, BANKNIFTY 2020, FINNIFTY 2021 and SENSEX 2023. In every one of the 876 the only difference is that the copied candles of the live futures are gone (`NIFTY26DECFUT` and the like). No other candle, Greek or contract was gained or lost, so no older file had to stay.
- 151 old NIFTY files, 28 February to 9 October 2018, hold nothing but copied candles of live futures. `fno` writes nothing for those days and names them.

## Checked against the raw answers

Four BANKNIFTY days of 2024; five NIFTY days of 2026, a weekend session and two expiry days among them, with 30 October 2018 and 28 June 2023; 6 May 2020 (BANKNIFTY); 9 September 2021 (FINNIFTY); two days each of SENSEX, RELIANCE and ACC; three of RELIANCE on BSE; twelve December days of as many names, taken at even steps through the list; and fourteen MCX files of CRUDEOIL, SILVERM, GOLD and ALUMINI, four of them `FUTURES`. For each day the script read every kept answer of the underlying that reaches it, 92,362 in all, and compared instruments, strikes, sides, expiries, minutes, flags and values both ways, 1,408,595 candles with Greeks among them.

- **Candles only the older of two answers holds.** On 28 June 2023 five options of December 2024 have 251 minutes in FYERS' plain answer that its later answer with the Greeks lacks. The writers' choice takes the later answer window by window, so they are in no day file, `CHAIN` included. Over the whole log that is 71,601 candles in 63 of the 98,033 windows answered both ways, all of NIFTY's options of June and December 2024. 11 of them traded; the rest repeat the last price with a volume of 0.
- **Contracts listed under two expiries** carry the right one on the days looked at: 28 June 2023, not the 29th, for NIFTY's June contracts, and 25 September 2023, not the 26th, for GOLD's.

`ssp-app check candles` from the image `ssp-app:1.9.0`, in a throwaway container with no network and the trial folder read-only, read all of December's 3,474 files: 1,348,809 frames, none refused, 5.5 s and 22 MB. MCX's files it counts as misnamed: it knows NSE and BSE.

## Live futures hold other contracts' candles

FYERS' history of a live future is a series by rank. `ZINC26DECFUT`, the nearest zinc future on 23 December, holds `ZINC26NOVFUT`'s candles to 30 November; the second nearest holds the second nearest's of then, and so on. The same is true on NSE and BSE.

- **Measured** from 1 August 2026 on every live future of 32 commodities and 11 NSE and BSE underlyings: on 5,392 of the 8,197 days before the last expiry at least nine in ten of its candles equal another contract's; on 1,996 days after it, none do.
- **`FUTURES` holds them today.** SRC-14 counts a live future from its listing, three months back. In the files of 15 October 2026, `26DECFUT` holds `26OCTFUT`'s or `26NOVFUT`'s candles in 170 of 220 NSE and BSE folders: `NIFTY26DECFUT` at 11:55 closes at 22,960.00 on 74,165 contracts, exactly `NIFTY26OCTFUT`. The days concerned are 30 September to 23 November 2026 for December's contract and 28 October to 23 November for January's (BSE to 26 November).
- **`fno` leaves them out** by a rule of its own (`rolls.py`). `FUTURES` of NSE and BSE were not touched: SRC-14 is the operator's.
- **The right candles can still be had:** FYERS' expired endpoint gives a contract by itself once it has expired, so December's could be asked whole after 29 and 31 December. The top-up will not do it by itself, because it asks only from where the kept answers end.

## `unconverted` on the real log

4 minutes, 414 MB, exit 6. With the trial folder beside `OHLC` it named 1,203,028 answers, among them:

- every 1-minute contract not in the trials: 1,098,878 answers of NSE, 56,009 of BSE and 47,166 of MCX;
- **24 December 2026 of the listed F&O:** 1,607 options and 106 futures are downloaded and in no `CHAIN` or `FUTURES` file;
- 450 cash answers from 3 to 24 December, of the stocks listed after the run date;
- the left stocks' futures and options, and the coarser steps, which the `leftfiles` track writes.

The first run named 924 windows of live futures that hold only other contracts' candles and 151 options of weeks when no strike had traded by an open, so that no chain can exist. Both are now counted as left out by rule.

## Not proven

- The whole run, its real hours and size, and four or five processes at once.
- The years before 2026 of the other stocks, and most of the commodities: beside December, only NIFTY, BANKNIFTY, FINNIFTY, SENSEX, RELIANCE on both exchanges, ACC, RAYMOND and M&MFIN were written, and CRUDEOIL, SILVERM, GOLD, GOLDPETAL and ALUMINI.
- The queue calling it. Its three calls are held by tests and were run by hand.

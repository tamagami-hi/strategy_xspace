# E29, part 1: the data there is

What the server holds on 2026-12-23, read while writing this plan, and what the API reaches of it. **This is the re-check of the 15 December inventory that tally's E15 waits for,** as far as the feed needs it: read-only, names and headers, no folder sizes, no decode of every file. That inventory is local and was made before the registry was retired (E9), the futures were corrected (E11, SRC-14), the day files were written (E14, SRC-15) and the Greeks were asked again (E17).

All under `/srv/data/DATA_DOWNLOADER`, a hard drive, so a first (cold) read is slower than a repeated one.

## The per-second archive, `ARCHIVE/`

| What | Days | Read by |
| --- | --- | --- |
| Chains of NIFTY, BANKNIFTY, FINNIFTY, SENSEX | 106, 2026-07-23 to 2026-12-23 | `ls` of each folder, `.p2` parts not counted |
| Chains of BANKEX, MIDCPNIFTY | 94, from 2026-08-10 | the same |
| `INDICES_FnO` (index futures and spots, five levels) | 94, to 2026-12-23 | the same |
| `STOCKS` (each F&O stock and its futures, five levels) | 106, to 2026-12-23 | the same |

- **Weekdays with no file:** 2026-09-14, 10-02, 10-20, 11-10 and 11-24. One Sunday has a file, 2026-11-08. The same five and one as on 15 December; 11-24 is SRC-9's holiday.
- 144 chain days up to 2026-08-31 are schema 1, whose strikes are not trusted (row 28, SRC-7): refused unless asked for.
- The replay store holds 95 of the days (`/health`, `store_days`).
- Options have one level of bid and ask, never five.

**The API reaches all of it.**

## The FYERS candles, `OHLC/`

| Folder | Holds | From | To | The API today |
| --- | --- | --- | --- | --- |
| `1MIN/INDEX/NSE`, `BSE` | 129 and 65 indices, one file a day each | 2017-12-07 (NIFTY, India VIX), 2019-05-28 (SENSEX) | 2026-12-21 | nothing |
| `1MIN/EQUITY/NSE` | every NSE stock, one file a day: 2,991 listed on 2026-12-21, 2,388 of them `-EQ` | 2017-12-07 | 2026-12-21 | nothing |
| `1MIN/CHAIN/NSE`, `BSE` | 224 (218 of them stocks) and 3 underlyings: the nearest expiry, about 50 strikes either side | 2018-10-10 (NIFTY, RELIANCE), 2023-08-07 (SENSEX) | indices 2026-12-21; stocks 2026-12-02 until the running top-up ends | nothing |
| `1MIN/FUTURES/NSE`, `BSE` | 224 and 17 underlyings | 2018-10-10 | as the chains | nothing |
| `1MIN/FNO` | older files with every strike and expiry: NIFTY, SENSEX (from 2023), BANKNIFTY (to 2020), FINNIFTY (2021 only). Written no more | 2018-02-28 | 2026-12-02 | nothing (decision 5) |
| `1DAY/INDEX`, `1DAY/EQUITY/NSE` | day candles, one file a year: 129 NSE and 68 BSE indices (`LRGCAP`, `MIDCAP` and `SMLCAP` have no minutes), all stocks | 1997 (stocks), 1998 (NIFTY) | **2026-12-02** | nothing (T5) |
| `3MIN` to `240MIN`, `1MONTH` | nothing | | | |
| `_raw` | FYERS' answers as received, MCX among them. Never read here | | | |

Read by `ls` of the first and last year of each, and by the headers of single files. Days a year for NIFTY's spot, 2017 to 2026: 16, 246, 245, 252, 248, 248, 246, 249, 249, 240.

**Four things found that matter here:**

1. **The day files stop at 2026-12-02** while the minutes reach 2026-12-21: 227 frames in the 2026 files of NIFTY, SENSEX, India VIX and the stocks. `tools.fyers days` has not run since the top-up. T4 and T5 fill such days from the minutes and say so; running it again is the downloader's step ([live.md](live.md#t13-the-checks-here-local)).
2. **603 of the 2,991 stocks have no key.** A key spells a stock's tradingsymbol, and the reader takes `NSE:<name>-EQ` alone. The rest are other series (358 `-SM`, 126 `-BE`, 67 `-ST` and a few more). A stock moved to `-BE` for a while has no `-EQ` row on those days, so its candles stop and start again. The manual says so.
3. **110 more indices could be asked for by key** (T9): of 194, seven are the classifier's, and 77 have names longer than the 15 characters a key holds.
4. **The BSE's futures folder holds 14 stocks' futures** (`FUTURES/BSE/RELIANCE`, …), contracts of their own beside the NSE's. The key's own segment picks the folder: `SFUT:BFO:…` never falls back to the NSE's file, nor the other way.

## What each key reaches

| Key | Seconds (archive) | Candles (files) |
| --- | --- | --- |
| `IDX:NSE:NIFTY` | its chain's spot | `INDEX/NSE/NIFTY` |
| `IDX:NSE:INDIAVIX` | NIFTY's chain, or another by `origin` | `INDEX/NSE/INDIAVIX`, ×100 as everywhere |
| `IDX:NSE:NIFTYIT` | none | T9 |
| `EQ:NSE:RELIANCE` | `STOCKS`, F&O stocks only | its `-EQ` row of the day's `EQUITY` file |
| `FUT:NFO:NIFTY:<expiry>`, `SFUT:…` | the matrices | the contract's row in `FUTURES/<exchange>/<name>` |
| `OPT:NFO:NIFTY:<expiry>:<strike>:CE` | its chain, on the days it was the chain's expiry | the same, in `CHAIN/<exchange>/<name>` |
| `SOPT:NFO:RELIANCE:…` | none | the same |

**An option has candles only on the days its expiry was the nearest one,** and only if its strike was within about 50 of that morning's spot. A weekly has about five days of candles, a stock's monthly about a month.

## How big, how fast

One file of each kind unpacked once on the server (Python's zstd, one core, the disk's cache warm or not is not known):

| File | Packed | Unpacked | Processor time |
| --- | --- | --- | --- |
| `EQUITY`, 2026-12-21, 1-minute | 3.7 MB | 102.7 MB | 0.081 s |
| `EQUITY`, 2026, day candles | 7.6 MB | 65.2 MB | 0.084 s |
| NIFTY's chain, 2026-12-21 | 0.44 MB | 7.4 MB | 0.005 s |
| NIFTY's spot / futures, 2026-12-21 | 7 KB / 15 KB | 81 KB / 151 KB | under 0.001 s |

- **The reader never holds an `EQUITY` file whole.** `read_candles` streams it, one minute (about 270 KB) at a time, and keeps the rows asked for. A 100-key day is about 3.6 MB of cells (375 minutes × 100 × 96 bytes).
- **A chain day held whole** is about 7.3 MB (375 × 203 × 96 bytes).
- **One stock's year of minutes** unpacks about 25 GB: 14 to 17 s of processor, 29 to 37 s at half a core, in four pages ([measured](../../../../market_data/reports/2026-12-24/e29-feed.md)). That is why T3 bounds a page by time, and why asking 100 stocks at once costs little more than one.

## The two sources differ

For NIFTY options on 2026-11-27 the 15 December check found: open interest identical at every minute's end; closes apart by ₹0 to ₹3.50; opens by up to ₹39; a minute's volume by up to 11%. FYERS builds its candles from its own ticks, and tickvault samples once a second. Neither is corrected to the other. An application must not splice them without knowing.

Also for the manual (T12):

- **An option that has not traded that day** shows an unchanging last price in the archive, equal to `ohlc_close`, which is an earlier day's. Its `volume` is 0. Its candles are absent.
- F&O minutes run to 15:39 from 2026-08-03 and 15:44 from 2026-12-07 (15:29 before). Index and stock minutes run to 15:29, and from 2026-12-07 to 15:39 for NIFTY, BANKNIFTY, SENSEX and the stocks.
- A day candle built from minutes does not close at the exchange's price: NIFTY's for 2024-06-04 is 21,996.45 where the NSE published 21,884.50 ([fyers-historical-data](../../../../market_data/reference/fyers-historical-data.md)).

## Not re-checked

Folder sizes, every file's readability, session gaps second by second, and the 15 December comparison of the two sources, which stands as it was measured. `ssp-app check candles` decodes a folder and counts refusals; T13 runs it over the folders its requests touch.

# E32: every raw download has its `.bin.zst`

**Status: done, in place on the server since 2026-12-25** ([the whole runs, and the install](../../../market_data/reports/2026-12-25/whole-conversion.md)): 443,291 files, with October's 49 short stocks asked again and `FUTURES` written by task 10's rule. The stocks that left F&O are still downloading, and the queue writes their day files itself as each part ends. Decision SRC-27. The operator: "strategyspace never reads any other files than .bin or .bin.zst for the saved data and archives, so every downloaded raw format must be converted into .bin and then .bin.zst for historical data access, like how the existing structures are written".

StrategySpace was checked for this: it opens market data only as `.bin` and `.bin.zst`, and nothing in it names `_raw`. So a candle that is only in `_raw` does not exist for it.

## What was only raw when this was planned

Read once from the downloader's own log (`_state/checkpoints.jsonl`) on 2026-12-25 at 00:45, without walking the saves. Counts are candles in the answers.

| What | Raw | Day files then |
| --- | --- | --- |
| MCX futures, 32 commodities, 2018 to now | 151 million | none |
| MCX options, 13 commodities, 2018 to now | 470 million | none |
| Stocks that left F&O, 99 stocks: futures | 58 million | none |
| The same stocks' options (stage 8, downloading) | growing, about 442,000 contracts | none |
| NSE stocks' options, 218 stocks | 4,457 million | the nearest expiry only, ATM and 50 strikes each side (`CHAIN`) |
| Other indices' options, 7 underlyings | 452 million | the nearest expiry only (`CHAIN`); BANKNIFTY to 2020 and FINNIFTY of 2021 whole in `FNO` |
| BSE stocks' options, 14 stocks | 0.9 million | none: a BSE stock has no cash candle, so no ATM and no chain |
| NIFTY and SENSEX options | 891 million | the nearest in `CHAIN`, the others in `EXPIRY`; every strike in `FNO` to 2026-12-02 |
| `3MIN` to `240MIN`, `1MONTH` | about 0.28 million | none |
| `1DAY` futures | 31 candles | none |
| Stocks and indices listed after the run date (2026-12-03) | a few | none: `frames` takes its folders from that day's masters |

Spots, cash and the listed F&O's futures are converted already.

## Where each goes

Only layouts that exist (`docs/market_data/reference/fyers-historical-data.md`; the server's `OHLC/README.md`). No new schema, no change to the engine.

- **`1MIN/FNO/<EXCH>/<NAME>/<YYYY>/<day>.bin.zst`** holds every strike, every expiry and the futures of one underlying on one day, in the `candles` schema version 2 (IV and the Greeks included), segment `FNO`. It was written for NIFTY, SENSEX, BANKNIFTY and FINNIFTY before BAR-6 and BAR-7, and is written again now for every F&O underlying. It needs no spot, so BSE's stocks and MCX fit it.
- **MCX** is the exchange `MCX` there: `1MIN/FNO/MCX/CRUDEOIL/2024/2024-03-28.bin.zst`, and a commodity's futures alone in `1MIN/FUTURES/MCX/<NAME>/…`, as for the other exchanges. A day is the calendar day in IST: MCX trades from 09:00 to 23:30 or 23:55.
- **Stocks that left F&O** get `CHAIN` and `FUTURES` files like any other stock's, and `FNO`. HFCL gets no `CHAIN`: its cash minutes of those years were never downloaded.
- **Coarser steps** go to `<step>/EQUITY` alone, the months to `1MONTH`. A run takes a coarser `CHAIN` and lists the days of a coarser `INDEX`, and every index, future and option candle FYERS answered at a coarser step repeats the minutes, so none of those is written ([the report](../../../market_data/reports/2026-12-25/left-stocks-and-coarser-files.md)).
- `EXPIRY` stays NIFTY's and SENSEX's alone (SRC-26).

**Rules that hold for every file:** a value FYERS did not give stays unknown, with its flag off; a candle with volume 0 is kept as received; a live future's candles before its own listing are other contracts' and are left out as `FUTURES` leaves them out (SRC-14, E11); where an answer with Greeks and one without cover the same window the same choice is made as today (`kept.preferred`); a file is written as `.partial` and renamed; nothing in `_raw` is changed or removed; no request goes to FYERS.

**A file that is already there** is not written again when it would be the same. An `FNO` file is replaced only by one that holds every value the old one held; if it does not, the old one stays and the day is named.

**Corrected while building tasks 1 and 2 (2026-12-25):**

- **No `FNO` file on the disk is of version 1.** All 3,943 are version 2, but every one that holds a live future of the download (`NIFTY26DECFUT` in a file of 2018) holds other contracts' candles under its name, and 306 of them hold nothing else. Such candles are left out and their loss does not keep the old file.
- **"Before its own listing" is not enough.** FYERS' series of a live future is by rank: until the last expiry before the download it holds the contract that had the rank then. `fno` counts a live future's candles from the day after that expiry, on every exchange. `FUTURES` of NSE and BSE followed SRC-14 and held other contracts' candles for about two months of 2026; task 10 gives them the same rule (SRC-29; [the reference](../../../market_data/reference/fyers-historical-data.md), "The wide files").
- **The files are compressed at zstd level 9,** not 17, which alone would have taken about 30 core-hours.

## Work

| Task | What | Track |
| --- | --- | --- |
| 1 | `python3 -m tools.fyers fno --from <day> --to <day> [--exchange NSE\|BSE\|MCX] [--underlying NAME] [--part 1/4] [--into <folder>]`: the `FNO` files of NSE and BSE | `fnofiles` |
| 2 | The same command for MCX, with MCX's `FUTURES` files | `fnofiles` |
| 3 | `python3 -m tools.fyers unconverted`: each raw answer that holds a candle and is in no day file, by kind, with the command that writes it; exit 0 when there is none | `fnofiles` |
| 4 | `frames --stage 8`: `CHAIN` and `FUTURES` of the stocks that left F&O; and the stocks and indices listed after the run date | `leftfiles` |
| 5 | The coarser steps, `1MONTH` and the `1DAY` futures | `leftfiles` |
| 6 | The queue converts what it has downloaded after each stage, so no later download stays raw | `leftfiles` |
| 7 | The whole runs on `beonedge`, a sample of each kind against the raw answers, the scan's cost on the test stack, the server's README | main |
| 8 | close | main |
| 9 | An expired NSE or BSE future asked whole, once, so that December's early days are its own; the writers take that answer before the live ones ([the report](../../../market_data/reports/2026-12-25/futures-own-candles.md)) | `ownfut` |
| 10 | `FUTURES` leaves out a live future's candles of other contracts, by `fno`'s rule (SRC-29) | `ownfut` |

**Size of it.** About 5,000 million candles in 2.2 million answers. `expiries` read about 45,000 candles a second on one core, so about 31 core-hours to read and roughly as much to compress: 12 to 16 hours on 4 or 5 processes. The market is closed from 25 to 27 December, which is the time to do it. The unit of work is one underlying and one year, so that an answer is read once and a process stays under 1 GB; each unit keeps a record with a digest of its answers, as `_state/expiries/` does, so a restart skips what is done and `unconverted` can read the records rather than the files.

**What it costs StrategySpace.** The market scan lists the `FNO` folder beside the others, though it opens no file there. About 370,000 more names join the 650,000 it lists now. The scan's time and `ssp-app`'s memory are measured on the test stack before live's next scan sees them; if the cost is not small, the files move to a folder the scan does not list.

## Not part of it

- StrategySpace trading any of it: later expiries, MCX, stocks out of F&O with no lot size. The engine is frozen; each needs a plan and the operator's word.
- The seconds archive, which market_data_dwndr writes as `.bin` and compresses to `.bin.zst` itself.
- Symbol lists and expiry lists (`_raw/masters`, `_raw/lists`): the downloader's own indexes, with no candle in them.

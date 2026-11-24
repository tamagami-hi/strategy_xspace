# NSE's SPAN and ELM files, read (C2 tasks 1 to 5), 2026-11-24

**Written by the `margin` track on 2026-11-24 over the files the operator's script stores on `beonedge` under `/srv/data/STRATEGY_SPACE/span/nse/`** (ANA-14, ANA-19, ANA-20): 57 day folders from 2026-09-01 to 2026-11-23, 54 complete and 3 `.partial`, 338 SPAN files, 2,640,442,211 bytes. There is no BSE or ICCL file. They were read over ssh with `ls` and `cat` only, and nothing was fetched from an exchange. No exchange file is committed here, only what was measured from them (NSE's terms). Each section says which task wrote it.

## 1. How it was read (task 1)

Every SPAN file was streamed from the store through [span_facts.py](span_facts.py), one JSON line a file, and the 338 lines were added up by [span_summary.py](span_summary.py) into [span-facts.txt](span-facts.txt). The times are each file's own `created` beside its `zippedAt` in the day's `manifest.json` ([file-times.txt](file-times.txt)). The ELM files of every day were read by [elm_facts.py](elm_facts.py) into [elm-facts.txt](elm-facts.txt). The contracts of one evening and the next morning were compared by [span_contracts.py](span_contracts.py).

```
ssh beonedge 'cat /srv/data/STRATEGY_SPACE/span/nse/<day>/<file>' | zstd -dcq | python3 -I span_facts.py <day>/<file>
python3 -I span_summary.py                    # over the 338 lines
python3 -I elm_facts.py                       # over 57 ael_ and 55 F_AEL_OPT_CONTRACTS files
python3 -I span_contracts.py nsccl.20261104.s.spn nsccl.20261105.i1.spn BhavCopy_NSE_FO_0_0_0_20261104_F_0000.csv.zip
```

## 2. Names, kinds and times (task 1)

- **The six names hold everywhere:** `nsccl.YYYYMMDD.i1` to `i5` and `.s`, each from a `.zip` of that name holding one `.spn`, stored as `.spn.zst`. Every file's `date` is its name's. `i1` to `i5` carry `isSetl` 0 and the qualifier `early`, `s` carries 1 and `final`; `fileFormat` is 4.00 in all 338.
- **`i1` is the begin-of-day file.** In 56 of 57 days it was finished the evening before, in one at 02:02 on the day itself (2026-10-28). None came after 02:02, so every stored day has one before its open.
- **`created` and the zip time hold minutes, no seconds:** the format is `YYYYMMDDhhmm` and the script drops the zip entry's seconds. The zip is never before `created`.

| kind | files | created | zipped | zipped after created, minutes: least, median, most |
| --- | --- | --- | --- | --- |
| `i1` | 57 | the evening before, or 02:01 | the evening before, or 02:02 | 0, 1, 2 |
| `i2` | 56 | 11:02 to 11:41 | 11:05 to 11:45 | 2, 3, 12 |
| `i3` | 56 | 12:31 to 12:33 | 12:33 to 12:38 | 1, 2, 6 |
| `i4` | 56 | 14:02 to 14:03 | 14:04 to 14:14 | 1, 2, 11 |
| `i5` | 56 | 15:31 to 15:33 | 15:33 to 15:53 | 1, 12, 21 |
| `s` | 57 | 16:05 to 17:33 | 16:06 to 17:34 | 0, 1, 1 |

- **`i5` falls either side of the 15:40 close** (F&O has traded to 15:40 since 2026-08-03): finished at 15:33 to 15:35 on the seven stored days to 2026-09-09, and at 15:43 to 15:53 on the 49 since, when it values only a position held past the close. (This line first said 15:30 and every day; corrected in task 5.)
- **The contracts of a day do not change through it:** on 2026-11-05 `i1` to `i5` hold the same 141,390 options and 1,344 futures, and `s` drops the 396 SENSEX options that expired that day. A strike first listed on a day is already in its `i1`: the 36,000 options NSE traded or listed on 2026-11-04 are all in the next morning's file, and the 38,351 of 2026-11-05's bhavcopy are all in that day's own `i1`.
- **An end-of-day file is not the next morning's:** the `s` of 2026-11-04 lacks 2,750 options of the next `i1` (new strikes, and 306 of COALINDIA, whose strikes a corporate action moved) and holds 161 that are gone from it. 138,617 of the 138,640 options in both have the same price. A book valued on `prior_eod` (ANA-16) can therefore meet `contract_missing`.

## 3. What a file holds (task 1)

- **Sizes:** 5,261,216 to 7,778,048 bytes stored; `nsccl.20261105.i1.spn` is 51,926,474 bytes of XML. 239 to 248 combined commodities, 18 of them NSE's test symbols, 1,085 to 1,344 futures and 96,378 to 159,050 options a file. 47,369,458 risk arrays over the 338 files, each of exactly 16 values.
- **Every amount is whole paise:** each `a`, `p` and `k` is written with 2 decimals, each underlying's `p` with 6 of which at most 2 are not zero, each spread's rate with 6 zeros. Composite deltas have 4 decimals (a future's 5). So the arithmetic is exact in integers.
- **Everything §4 of the plan refuses is absent from all 338 files:** the short option minimum is 0, `cvf` 1 everywhere, every spread's method `F`, every scaling factor, adjustment rate and spread ratio 1, every spread two legs `A` then `B` of its own commodity with rising priorities, every portfolio linked under its own commodity's name, no contract twice. `interSpreads` holds one empty `dSpread`.
- **The extreme moves are double the scan range at 35%** in the arrays: for every future of 2026-11-05's `i1` outside the test symbols, scenario 15 is 35% of the loss at twice the range (1,326 futures, to 0.349 in four low-priced ones). The file's own `pointDef` says three times at 30%, which no array holds. Nothing reads `pointDef`.
- **The scan ranges are the plan's:** 9.3% of the underlying for index futures and near options, 17.7% for index options over 9 months (NIFTY from 2027-09-28, SENSEX from 2027-09-30 on 2026-11-05), 14.2% and above for stocks.
- **A file's prices are its own time's.** `i1`'s option prices are the last session's settlement prices (35,105 of 36,000 equal the bhavcopy's settlement price, 9,853 its close); `i2` to `i5` carry the prices, the underlyings and the scan ranges of their own run: NIFTY reads 23,960.60 in 2026-11-05's `i1`, 24,369.25 in `i2` and 24,536.60 in `i5`.
- **Delivery, ad hoc and concentration margins are not in it.**

## 4. The expiry day (task 1)

- **The file itself sets an expiring contract apart.** A commodity with a contract expiring on the file's date has two `scanTiers`, the first that date alone and the second the rest. Every other commodity has one. Over the 338 files the two sets are equal, but for BAJAJHLDNG on 2026-10-29, whose every contract expired that day (one tier, that day).
- **No `dSpread` names a contract expiring on the file's date,** in any file. So no calendar spread crosses the day.
- **Stocks split like indices:** 2026-09-24 (212 commodities), 2026-09-29 (217), 2026-10-27 (220), 2026-10-29 (215) and 2026-11-23 (225). NCL's own start date cannot be read from these files; the earliest stock expiry stored is 2026-09-24, and it is in force there.

## 5. The ELM files (task 1)

| | `F_AEL_OPT_CONTRACTS_DDMMYYYY.csv.gz` | `ael_DDMMYYYY.csv` |
| --- | --- | --- |
| stored | 55 of 57 days (not 2026-09-04 and 2026-09-07) | 57 of 57 |
| holds | no header; instrument, symbol, expiry, strike, `CE`/`PE`/`XX`, a number that is 0 in all 7,763,178 rows, the total ELM % | symbol, `OTH` or `OTM`, normal %, additional % for the trade date, total % |
| of | every contract of that day's `i1`, futures as `XX` with strike -1: the row count equals the file's contracts on all 55 days | stocks only, 2 rows a symbol |

- **A file serves its own date:** the `ael_` header reads "Additional ELM% for Trade Date" and that date in all 57. In the contract file of 2026-11-05 the 3% starts at NIFTY's 26,400 CE and ends at its 21,550 PE, 10% from 2026-11-04's close of 23,960.60.
- **It holds the expiry day's 2% for index options:** on all 25 of the 55 days with an index option expiring, every such row reads 4% or 5% where the same strikes read 2% or 3% before, calls and puts alike, NIFTY's and SENSEX's. An expiring index future stays at 2%, and an expiring stock option is not raised. So nothing is added to it.
- **The two agree** on every stock row they share (6,525,040 rows; the 990 that differ are the 18 test symbols, which `ael_` does not list), and `ael_`'s total is its normal plus its additional in all 24,356 rows. The additional reaches 15% for some stocks.
- **When a file was published is not stored:** `manifest.json` gives a zip time for SPAN files alone. Its content is the previous close and its own trade date, so it is taken as in force for the whole of that date.

## 6. Each unconfirmed fact of the plan (task 1)

| The plan's fact | Now |
| --- | --- |
| §2 the end-of-day name `…s.zip`, and `i1` to `i5` | confirmed, §2 above; `original.i01.spn` is not used |
| §2 format 4.00, about 50 MB, about 2.2 million values, 239 underlyings | confirmed: 51.9 MB, 2,283,744 futures' and options' values, 239 to 248 commodities |
| §2 whether begin-of-day files are kept in the archive | yes: the Archives downloads of 2026-09-01 to 2026-11-04 hold `i1` to `i5` and `s` (ANA-19's backfill). How far back before 2026-09-01 is not settled |
| §2 the ELM files' names and columns | corrected: `F_AEL_OPT_CONTRACTS`, not `F_AEL_OTM_CONTRACTS`, and it holds every contract |
| §2 one file may serve both exchanges | `nsccl` holds SENSEX, BANKEX and SENSEX50, by those names, in all 338 files, and the ELM file holds their contracts. ICCL's own files are not here, so ICCL's figures for them stay open |
| §3 the split for index derivatives, and NCL's date for stocks | in force for both on every stored expiry, read from the file's own tiers; NCL's start dates are not settled, and no file needs them |
| §3 the expiry day's 2% | NSE's contract file already includes it; ICCL's is not settled |
| §3 the inter-commodity spreads are empty | confirmed |
| §4 the array's order and the extremes | confirmed from the values; `pointDef` disagrees with them |
| §5 the latest file is applied to live portfolios (SEBI) | no file can show it: not settled. ANA-15 decides it here |
| §11 ICCL's `cc` names, its kinds and times | not settled: no ICCL file exists here |

## 7. Parse time and memory, before the reader (task 1)

On `falcon` (Intel Core Ultra 7 155H), over 2026-11-05's `i1`: `zstd -dc` 0.075 s; marginism 0.1.1's parser (commit `733c56d`, Python 3.13.15) 4.56 s and `VmHWM` 184,648 kB for every underlying, 3.23 s and 35,580 kB for NIFTY alone. §8 has the reader's own.

## 8. The reader, over every stored file (task 2)

`ssp-core::span::read` built in release and run from a scratch harness on `falcon` over each of the 338 files, streamed as in §1, three at once: **all 338 were read and none refused,** 47,369,458 contracts, the same number §3 counts in Python. It took 507 to 1,656 ms a file, median 888, at `VmHWM` 32.0 to 45.0 MiB.

Alone, over files already on `falcon` (2026-11-05's `i1`, `i2`, `i3`), as an analysis opens one, hash checked first:

| | time | `VmHWM` |
| --- | --- | --- |
| the first open: read, hash, parse 51.9 MB of XML, write the compact table | 816 to 846 ms | 41.5 to 42.3 MiB |
| every later open, a fresh process: NIFTY's 4,118 contracts from the compact table | 3.9 to 4.1 ms | 8.3 to 8.5 MiB |

The compact table of a whole file is 3,684,612 to 3,687,090 bytes, about half its `.spn.zst`; encoding it takes 54 to 59 ms. A `market_read` job has 384 MiB, so six files of a day fit many times over. A run over one day's five files costs about 4 s the first time and 20 ms after.

## 9. The ELM readers, over every stored day (task 3)

`ssp-core::span::elm`, built in release and run from a scratch harness on `falcon` over the 57 `ael_` and 55 contract files: none refused, 7,409,015 contract rates held for the 218 or so stocks and seven indices asked for. One day's contract file takes at most 104 ms for every underlying and 16 ms for NIFTY alone. 2026-09-04 and 2026-09-07 have no contract file, so an option held then is `no_elm` and a stock's future takes its stock's rate from `ael_`.

## 10. Three real NIFTY books beside marginism (task 4)

Worked by `ssp-core::margin` from a scratch harness and by marginism 0.1.1 ([real_books.py](real_books.py)) over the same files, the strikes chosen by each from the file itself: nearest expiry, ATM the strike nearest the file's underlying, the wings the call above and the put below whose prices in the file are nearest ₹5.00, 1 lot = 65. **All 42 books agree to the paisa on scan, NOV, SPAN, calendar and ELM.** marginism's ELM is its hard-coded 2% and, on 2026-11-17 and 2026-11-23 (the books' expiry), 2% more; ours is read from each day's contract file. Amounts are rupees: SPAN is the scan less the net option value (negative for a net seller), ELM is on the two short options at the file's underlying, or on the future at its price. Premium payable is 0 for the first two books. **These are the exchange's figures for the book on that file, for the operator to hold beside a broker's calculator; nothing is tuned to any.**

| file | underlying | expiry, ATM | book | scan | NOV | SPAN | ELM | SPAN + ELM | marginism's SPAN, ELM |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-04 i1 | 23,810.85 | 2026-11-09, 23,800 | straddle | 120,645.20 | -24,352.25 | 144,997.45 | 61,908.21 | 206,905.66 | 144,997.45, 61,908.21 |
| 2026-11-04 i1 | 23,810.85 | 2026-11-09, 23,800 | four legs, wings 24,850 CE and 21,750 PE | 108,421.95 | -23,689.25 | 132,111.20 | 61,908.21 | 194,019.41 | 132,111.20, 61,908.21 |
| 2026-11-04 i1 | 23,810.85 | 2026-11-09, 23,800 | one future of 2026-11-23 bought | 145,037.75 | 0.00 | 145,037.75 | 30,914.65 | 175,952.40 | 145,037.75, 30,914.65 |
| 2026-11-05 i1 | 23,960.60 | 2026-11-09, 23,950 | straddle | 122,753.15 | -21,186.75 | 143,939.90 | 62,297.56 | 206,237.46 | 143,939.90, 62,297.56 |
| 2026-11-05 i1 | 23,960.60 | 2026-11-09, 23,950 | four legs, wings 25,050 CE and 22,550 PE | 70,337.15 | -20,536.75 | 90,873.90 | 62,297.56 | 153,171.46 | 90,873.90, 62,297.56 |
| 2026-11-05 i1 | 23,960.60 | 2026-11-09, 23,950 | one future of 2026-11-23 bought | 145,925.00 | 0.00 | 145,925.00 | 31,161.91 | 177,086.91 | 145,925.00, 31,161.91 |
| 2026-11-16 i1 | 25,144.30 | 2026-11-17, 25,150 | straddle | 136,389.50 | -17,732.00 | 154,121.50 | 65,375.18 | 219,496.68 | 154,121.50, 65,375.18 |
| 2026-11-16 i1 | 25,144.30 | 2026-11-17, 25,150 | four legs, wings 26,050 CE and 24,400 PE | 42,579.55 | -17,091.75 | 59,671.30 | 65,375.18 | 125,046.48 | 59,671.30, 65,375.18 |
| 2026-11-16 i1 | 25,144.30 | 2026-11-17, 25,150 | one future of 2026-11-23 bought | 152,810.45 | 0.00 | 152,810.45 | 32,722.30 | 185,532.75 | 152,810.45, 32,722.30 |
| 2026-11-17 i1 | 25,291.10 | 2026-11-17, 25,300 | straddle | 142,939.55 | -11,644.75 | 154,584.30 | 131,513.72 | 286,098.02 | 154,584.30, 131,513.72 |
| 2026-11-17 i1 | 25,291.10 | 2026-11-17, 25,300 | four legs, wings 25,700 CE and 24,800 PE | 22,220.90 | -10,994.75 | 33,215.65 | 131,513.72 | 164,729.37 | 33,215.65, 131,513.72 |
| 2026-11-17 i1 | 25,291.10 | 2026-11-17, 25,300 | one future of 2026-11-23 bought | 153,673.65 | 0.00 | 153,673.65 | 32,881.68 | 186,555.33 | 153,673.65, 32,881.68 |
| 2026-11-20 i1 | 25,514.30 | 2026-11-23, 25,500 | straddle | 135,362.50 | -17,618.25 | 152,980.75 | 66,337.18 | 219,317.93 | 152,980.75, 66,337.18 |
| 2026-11-20 i1 | 25,514.30 | 2026-11-23, 25,500 | four legs, wings 26,200 CE and 24,600 PE | 38,862.85 | -16,965.00 | 55,827.85 | 66,337.18 | 122,165.03 | 55,827.85, 66,337.18 |
| 2026-11-20 i1 | 25,514.30 | 2026-11-23, 25,500 | one future of 2026-11-23 bought | 154,940.50 | 0.00 | 154,940.50 | 33,192.90 | 188,133.40 | 154,940.50, 33,192.90 |
| 2026-11-23 i1 | 25,800.60 | 2026-11-23, 25,800 | straddle | 144,435.20 | -15,119.00 | 159,554.20 | 134,163.12 | 293,717.32 | 159,554.20, 134,163.12 |
| 2026-11-23 i1 | 25,800.60 | 2026-11-23, 25,800 | four legs, wings 26,300 CE and 24,750 PE | 56,751.50 | -14,452.75 | 71,204.25 | 134,163.12 | 205,367.37 | 71,204.25, 134,163.12 |
| 2026-11-23 i1 | 25,800.60 | 2026-11-23, 25,800 | one future of 2026-11-23 bought | 156,289.90 | 0.00 | 156,289.90 | 33,507.89 | 189,797.79 | 156,289.90, 33,507.89 |
| 2026-11-05 i2 | 24,369.25 | 2026-11-09, 24,350 | straddle | 126,840.35 | -19,493.50 | 146,333.85 | 63,360.05 | 209,693.90 | 146,333.85, 63,360.05 |
| 2026-11-05 i2 | 24,369.25 | 2026-11-09, 24,350 | four legs, wings 25,450 CE and 23,000 PE | 66,668.55 | -18,827.25 | 85,495.80 | 63,360.05 | 148,855.85 | 85,495.80, 63,360.05 |
| 2026-11-05 i2 | 24,369.25 | 2026-11-09, 24,350 | one future of 2026-11-23 bought | 148,413.85 | 0.00 | 148,413.85 | 31,736.38 | 180,150.23 | 148,413.85, 31,736.38 |
| 2026-11-05 i3 | 24,429.00 | 2026-11-09, 24,450 | straddle | 127,408.45 | -18,226.00 | 145,634.45 | 63,515.40 | 209,149.85 | 145,634.45, 63,515.40 |
| 2026-11-05 i3 | 24,429.00 | 2026-11-09, 24,450 | four legs, wings 25,450 CE and 23,050 PE | 70,463.90 | -17,572.75 | 88,036.65 | 63,515.40 | 151,552.05 | 88,036.65, 63,515.40 |
| 2026-11-05 i3 | 24,429.00 | 2026-11-09, 24,450 | one future of 2026-11-23 bought | 148,777.85 | 0.00 | 148,777.85 | 31,822.83 | 180,600.68 | 148,777.85, 31,822.83 |
| 2026-11-05 i4 | 24,554.40 | 2026-11-09, 24,550 | straddle | 126,759.10 | -20,247.50 | 147,006.60 | 63,841.44 | 210,848.04 | 147,006.60, 63,841.44 |
| 2026-11-05 i4 | 24,554.40 | 2026-11-09, 24,550 | four legs, wings 25,650 CE and 23,100 PE | 72,226.05 | -19,597.50 | 91,823.55 | 63,841.44 | 155,664.99 | 91,823.55, 63,841.44 |
| 2026-11-05 i4 | 24,554.40 | 2026-11-09, 24,550 | one future of 2026-11-23 bought | 149,541.60 | 0.00 | 149,541.60 | 31,994.30 | 181,535.90 | 149,541.60, 31,994.30 |
| 2026-11-05 i5 | 24,536.60 | 2026-11-09, 24,550 | straddle | 126,430.85 | -20,751.25 | 147,182.10 | 63,795.16 | 210,977.26 | 147,182.10, 63,795.16 |
| 2026-11-05 i5 | 24,536.60 | 2026-11-09, 24,550 | four legs, wings 25,700 CE and 23,350 PE | 56,263.35 | -20,098.00 | 76,361.35 | 63,795.16 | 140,156.51 | 76,361.35, 63,795.16 |
| 2026-11-05 i5 | 24,536.60 | 2026-11-09, 24,550 | one future of 2026-11-23 bought | 149,433.05 | 0.00 | 149,433.05 | 31,954.26 | 181,387.31 | 149,433.05, 31,954.26 |
| 2026-11-17 i2 | 25,404.80 | 2026-11-17, 25,400 | straddle | 144,964.95 | -6,682.00 | 151,646.95 | 132,104.96 | 283,751.91 | 151,646.95, 132,104.96 |
| 2026-11-17 i2 | 25,404.80 | 2026-11-17, 25,400 | four legs, wings 25,600 CE and 25,200 PE | 5,964.40 | -6,035.25 | 11,999.65 | 132,104.96 | 144,104.61 | 11,999.65, 132,104.96 |
| 2026-11-17 i2 | 25,404.80 | 2026-11-17, 25,400 | one future of 2026-11-23 bought | 154,364.60 | 0.00 | 154,364.60 | 33,086.30 | 187,450.90 | 154,364.60, 33,086.30 |
| 2026-11-17 i3 | 25,486.60 | 2026-11-17, 25,500 | straddle | 146,006.90 | -6,080.75 | 152,087.65 | 132,530.32 | 284,617.97 | 152,087.65, 132,530.32 |
| 2026-11-17 i3 | 25,486.60 | 2026-11-17, 25,500 | four legs, wings 25,650 CE and 25,300 PE | 5,948.80 | -5,330.00 | 11,278.80 | 132,530.32 | 143,809.12 | 11,278.80, 132,530.32 |
| 2026-11-17 i3 | 25,486.60 | 2026-11-17, 25,500 | one future of 2026-11-23 bought | 154,861.85 | 0.00 | 154,861.85 | 33,185.10 | 188,046.95 | 154,861.85, 33,185.10 |
| 2026-11-17 i4 | 25,455.30 | 2026-11-17, 25,450 | straddle | 146,426.80 | -4,186.00 | 150,612.80 | 132,367.56 | 282,980.36 | 150,612.80, 132,367.56 |
| 2026-11-17 i4 | 25,455.30 | 2026-11-17, 25,450 | four legs, wings 25,550 CE and 25,350 PE | 2,250.95 | -3,526.25 | 5,777.20 | 132,367.56 | 138,144.76 | 5,777.20, 132,367.56 |
| 2026-11-17 i4 | 25,455.30 | 2026-11-17, 25,450 | one future of 2026-11-23 bought | 154,671.40 | 0.00 | 154,671.40 | 33,137.26 | 187,808.66 | 154,671.40, 33,137.26 |
| 2026-11-17 i5 | 25,387.40 | 2026-11-17, 25,400 | straddle | 148,344.95 | -819.00 | 149,163.95 | 132,014.48 | 281,178.43 | 149,163.95, 132,014.48 |
| 2026-11-17 i5 | 25,387.40 | 2026-11-17, 25,400 | four legs, wings 26,650 CE and 22,850 PE | 148,344.95 | -802.75 | 149,147.70 | 132,014.48 | 281,162.18 | 149,147.70, 132,014.48 |
| 2026-11-17 i5 | 25,387.40 | 2026-11-17, 25,400 | one future of 2026-11-23 bought | 154,258.65 | 0.00 | 154,258.65 | 33,013.50 | 187,272.15 | 154,258.65, 33,013.50 |

The four-leg book's wings at ₹5 sit far out on some days (21,750 to 24,850 around 23,800 on 2026-11-04), and the nearer they are the more they cut the scan: 108,421.95 there, 70,337.15 on 2026-11-05. Its ELM is the straddle's, since ELM does not net.

## 11. The day walk over six real days (task 5)

`ssp-core::margin::walk` run from a scratch harness on `falcon` over 2026-11-04, 05, 16, 17, 20 and 23, the strikes of §10 taken from each day's `i1`, sold at 09:20:00 and bought back at 15:20:00, 1 lot = 65. Rupees, at the day's peak moment:

| day | straddle: span, ELM, `M_t`, peak | four legs: span, ELM, `M_t`, peak |
| --- | --- | --- |
| 2026-11-04 | 149,203.60, 62,138.57, 211,342.17 at 14:05:00 | 132,111.20, 61,908.21, 194,019.41 at 09:20:00 |
| 2026-11-05 | 187,649.15, 63,841.44, 251,490.59 at 14:05:00 | 89,896.95, 63,360.05, 153,257.00 at 11:06:00 |
| 2026-11-16 | 157,338.35, 65,653.12, 222,991.47 at 12:36:00 | 59,671.30, 65,375.18, 125,046.48 at 09:20:00 |
| 2026-11-17, expiry | 165,387.30, 132,530.32, 297,917.62 at 12:34:00 | 33,215.65, 131,513.72, 164,729.37 at 09:20:00 |
| 2026-11-20 | 169,237.90, 66,936.87, 236,174.77 at 14:06:00 | 56,617.60, 66,419.47, 123,037.07 at 11:07:00 |
| 2026-11-23, expiry | 175,392.10, 132,451.80, 307,843.90 at 14:07:00 | 71,204.25, 134,163.12, 205,367.37 at 09:20:00 |

Each day read four files (`i1` to `i4`; `i5` was after the exit) and none was unknown. The premium payable is 0 for both, net sellers. A straddle sold at 15:00:00 on 2026-11-04 and bought back at 10:00:00 the next day peaks at 15:44:00 on the first day, at `i5` (214,446.96), and at the open on the second, on that day's own `i1` (215,156.11).

The first walk of the six days parsed 24 files in 18.2 s (0.76 s each) at `VmHWM` 59.2 MiB, the harness's own reading of the six `i1` files included; every walk after it took 126 to 133 ms, 21 to 22 ms a day, at 40.8 MiB. So a first analysis of 57 days costs about three minutes and any later one about 1.3 s, inside a `market_read` job's 384 MiB. The 25 compact tables are 88 MB.

## 12. For the operator, not decided here (Q-65 to Q-70)

1. **A BSE index under NCL's file (Q-65).** `nsccl` holds SENSEX and BANKEX and their ELM. Meanwhile each underlying reads its own exchange's clearing corporation, ICCL's files are not stored, and a SENSEX or BANKEX day is `no_file`.
2. **A stamp's minute (Q-66).** `created` and the zip time hold minutes. Meanwhile a file counts from the second after that minute (11:06:00 for 11:05), the first at which it surely existed. Read as the minute's start it would count from 11:05:00. Only a fill inside that minute can tell the two apart.
3. **A day the archive could not open, with a position held across it (Q-67).** Meanwhile it is a held day and its margin is worked out, since no market day is opened for it; its P&L is unknown, so §8's mean daily return on margin will be too.
4. **A begin-of-day file finished after the open (Q-68).** None has been (the latest is 02:02). Meanwhile the moments before it are `no_file`: ANA-16's stand-in is read as for a day that has none.
5. **The delivery window (Q-69).** Meanwhile a stock's future held from four sessions before its expiry to it marks the day a floor. Two brokers' pages give four days (Zerodha, Navia, read by search on 2026-11-24); NCL's own text was not read.
6. **The ELM file's publication time (Q-70)** is not stored. Meanwhile it is in force for the whole of its trade date, which its own heading names.

## 13. `ssp-app check span` over the six days (task 6)

Built in release and run on `falcon`: over the six days copied there it read 36 files, refused none and found none missing, in 49.2 s at 54.4 MiB (`peak_rss_kib` 55,744); on one day with a book, 2026-11-05's six files took 7.5 s (815 to 1,723 ms each, another build running beside it). The two commands the operator's check needs, on any machine that holds the folder:

```
ssp-app check span --span <folder> --from 2026-11-05 --to 2026-11-05 \
  --leg NIFTY:2026-11-09:23950:CE:-65 --leg NIFTY:2026-11-09:23950:PE:-65 \
  --leg NIFTY:2026-11-09:25050:CE:65 --leg NIFTY:2026-11-09:22550:PE:65
ssp-app check span --span <folder> --from 2026-11-17 --to 2026-11-17 \
  --leg NIFTY:2026-11-17:25300:CE:-65 --leg NIFTY:2026-11-17:25300:PE:-65 \
  --leg NIFTY:2026-11-17:25700:CE:65 --leg NIFTY:2026-11-17:24800:PE:65
```

| file | in force from | underlying | scan, scenario | NOV | SPAN | ELM | SPAN + ELM |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-05 i1 | 2026-11-04 21:18:00 | 23,960.60 | 70,337.15, 14 | -20,536.75 | 90,873.90 | 62,297.56 | 153,171.46 |
| 2026-11-05 i2 | 11:06:00 | 24,369.25 | 59,220.20, 14 | -30,676.75 | 89,896.95 | 63,360.05 | 153,257.00 |
| 2026-11-05 i3 | 12:34:00 | 24,429.00 | 56,416.10, 14 | -33,247.50 | 89,663.60 | 63,515.40 | 153,179.00 |
| 2026-11-05 i4 | 14:05:00 | 24,554.40 | 49,021.05, 14 | -40,381.25 | 89,402.30 | 63,841.44 | 153,243.74 |
| 2026-11-05 i5 | 15:44:00 | 24,536.60 | 51,486.50, 14 | -37,989.25 | 89,475.75 | 63,795.16 | 153,270.91 |
| 2026-11-17 i1 | 2026-11-16 20:54:00 | 25,291.10 | 22,220.90, 5 | -10,994.75 | 33,215.65 | 131,513.72 | 164,729.37 |

They are §10's figures where the file is the same. Each scenario's line gives every leg's loss and the book's, so a difference from a calculator can be read leg by leg.

## 14. The job, the worker and the page (tasks 7 to 9)

Run on `falcon` through the app's own API and the worker (`ui/tests/e2e/serve.sh` on another port, no browser), over `tests/fixtures/examples` and a SPAN day that `ui/tests/e2e/spanDays.mjs` writes by hand: the builder's default NIFTY straddle, one lot of 65.

| run | reads |
| --- | --- |
| 2026-10-28, capital ₹50,000 | peak 72,800.00 at 09:20:03: SPAN 7,800.00, ELM 65,000.00, premium 0.00; 1 day above the capital; the day's net P&L -7,078.19 is -9.72% of it |
| 2026-10-26 to 2026-10-28, no file stored for the 26th | 2 days held, 1 unknown ("1 with no SPAN file in force"), every figure null with "every held day's margin", the 28th's row and bar kept |

`ssp-app check span` over the same files gives SPAN 7,800.00 and ELM 65,000.00 for the two legs, worked by hand as 65 × 100.00 of scan, 2 × 65 × 10.00 of net option value and 2 × 2% × 25,000 × 65. The compact table was written at `market/span/nse/2026-10-28/` under the data folder, and deleting the analysis answered 204. Nothing here is measured on real files or on `beonedge`: that is task 10's.

Tests at the end of task 9: 2,954 Rust (`cargo test --workspace --locked`), 1,692 Vitest, and 1,032 of the worker's 1,033, the one failing being the metrics fixture's manifest, stale at this branch's base and fixed on `main` by `e98eb2e4`. `cargo llvm-cov --locked -p ssp-core --lib --summary-only -- margin span exposure::step` covers 97.4% of the lines under `span` and `margin` (51 of 1,945 missed); the worker's whole suite covers 98%.

## 15. After the independent review

Built in the review's order; each point's test was seen failing on its assertion first. Nothing here is measured on real files.

1. **A held day across a gap** has a margin and no P&L, and the gap day is in no net series, so the return on the peak margin, the same annualised and the maximum drawdown were shown whole over a peak that includes it. All four returns are now null, "every day's net P&L" (Q-67). A gap day that held nothing is in none of them, and changes nothing.
2. **A day stored only as `<date>.partial`** was margined with nothing said. It stays known (plan §9), and the day, each file read out of it, the count of days held and both tables say the files were stored only in part. A stand-in out of a partial session marks the day and only its own file.
3. **A folder or file that cannot be read** read as "no SPAN file" when the folder's own state could not be asked for. It is `unreadable` now, with the folder's or the file's name and the kind of error, never a path, and it also stops the search for a stand-in: no older session is tried past one that cannot be read. `check span` lists such a day as refused. A deploy asks as uid 10001, in a throwaway container, whether the newest day can be listed and its first file read, and Diagnose asks the modes; both are warnings. The archive has no such check to copy: its files are 0600 to uid 10001, so the app's start proves them.
4. **A compact table that cannot be kept** failed the whole analysis. It is said once a walk, and the margin goes on from the parsed file. A leftover of a dead write goes when its table is next written; the writes of one process wait for each other, so a live one is never taken for dead.
5. **A rollback** died without the SPAN folder though the release it restores mounts none. Only a deploy and a reload assert it now, and only for a release whose compose file mounts it.
6. **Two exchanges in one view** cannot come from a run, which has one underlying, but the walk would have used the first one's session and answered. It refuses now, naming the trade.
7. **The expiry split over a stand-in is right as built,** so nothing changed. SEBI 2024/132 §5.2 takes the calendar spread's benefit away on the day of expiry for the contracts expiring that day (read on 2026-11-24 through a search provider's summary, as the plan's sources were; a 2026-02-05 circular does the same for single stocks from 2026-05-05, so both hold over the whole archive). It names a day and no file. The evening before's file holds the contracts that expire today in its rest tier, with a spread to the later ones, because on its own date they were not expiring; NCL's begin-of-day file for the day would hold them apart. So the split goes by the margin's day. Worked by hand in `in_force.rs`, a file of 2026-11-09 with two tiers standing in on 2026-11-10, its second weekly's expiry, one lot of 65: short the expiring 24,000 call (worst 2,140.00) and long the 2026-11-23 one (worst 299.00): scan 65 × (2,140.00 + 299.00) = 158,535.00, less an option value of 65 × (300.00 − 260.00) = 2,600.00, is 155,935.00, with ELM 2% × 24,000 × 65 = 31,200.00. Following the file's tiers instead gives 15,730.00, a tenth of it.
8. **The release before (16dea136) after a rollback.** `later_kind.rs` copied into an export of 16dea136 passes there for `margin` and for a kind it never heard of: an analysis of it lists, reads its report and figure, and is removed with its folder; a queued market read of it ends failed and says so; a run's delete takes everything. Its worker ends an `analysis` job of it failed ("names analyses not built: margin") and runs the next one; its pages open the report and the analysis's own page, under the worker's own names. One thing is left behind there: deleting a margin whose analysis never finished leaves its `view/` on disk until its run goes, as for any kind that release does not know. The three tests stay here for the next kind.
9. **A carried long option (Q-71):** its premium is in `M_t` only on the day it was paid, so a later day's margin does not hold it. Each such day says so, and the count of days held says on how many.

## 16. SENSEX and BANKEX from NSE Clearing's files (task 13)

The operator's answer to Q-65 (ANA-26). Read on `falcon` over copies of 2026-11-05's and 2026-11-12's `i1`, contract ELM and `ael_` files:

| file | options | with a 16-value risk array that is not all zero | expiries |
| --- | --- | --- | --- |
| 2026-11-05 i1, SENSEX | 3,792 | 3,792 | 23, its weeklies on Thursdays from 2026-11-05 |
| 2026-11-05 i1, BANKEX | 1,010 | 1,010 | 2026-11-26, 2026-12-31, 2027-01-28 |
| 2026-11-05 i1, NIFTY, for comparison | 4,115 | 4,007 | |

`ssp-app check span --kind i1 --leg …` over them, each a short straddle of one lot at the file's underlying, in rupees:

| file | book | underlying | scan | NOV | SPAN | ELM | SPAN + ELM |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 2026-11-05 | SENSEX 2026-11-12 77,300, 20 | 77,301.40 | 115,833.40 | -26,903.00 | 142,736.40 | 61,841.12 (2%) | 204,577.52 |
| 2026-11-05 | SENSEX 2026-11-05 77,300, 20, its expiry day | 77,301.40 | 133,180.20 | -12,347.00 | 145,527.20 | 123,682.24 (4%) | 269,209.44 |
| 2026-11-12 | SENSEX 2026-11-12 81,900, 20, its expiry day | 81,879.40 | 141,137.00 | -17,826.00 | 158,963.00 | 131,007.04 (4%) | 289,970.04 |
| 2026-11-05 | BANKEX 2026-11-26 62,900, 30 | 62,872.51 | 117,624.30 | -59,793.00 | 177,417.30 | 75,447.02 (2%) | 252,864.32 |

The first is worked by hand too: scenario 11 loses 129,345.40 on the call and gains 13,512.00 on the put; the option value is 20 x (669.55 + 675.60); the ELM is 2% of 77,301.40 x 20 for each leg. The same run over the same file gave the four-leg NIFTY book's 153,171.46 (§10). None of these was put beside a broker's calculator. ICCL's own figures for these contracts are not known here.

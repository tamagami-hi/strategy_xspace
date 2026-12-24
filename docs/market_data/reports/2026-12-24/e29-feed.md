# E29's feed on beonedge, 2026-12-24

**Written by the `feedreport` track, from runs between 03:33 and 04:13 and again from 04:24 to 04:28 IST, before the day's session.** This is steps 2 to 4 of [T13](../../../plans/next/board/e29-feed/live.md#t13-the-checks-here-local). Never rewritten, but for one correction made the same day and [marked](#fyers-adjusts-the-cash-candles-and-some-contracts); a later check gets a report of its own.

**The result:**

- **Right.** 49,960,087 values of 4,473,808 candles equal the same files read by `tools/fyers`' own Python decoder, and 21,628,878 absent ones are absent. Nothing differed. The minute chains, their Greeks and the listings are right too.
- **Within its limits.** The most the process held was 86.7 MiB of its 256, with three heavy requests at once. The longest page took 60.3 s to its first byte, where the page's own 60 s cut it, against a limit of 90 s.
- **One slow route.** `instruments` for NIFTY takes about 6 s on a day the archive holds, nearly all of it one database query ([faults](#faults)). The query was rewritten the same night (`569008ea`): measured again with the new binary at 08:30, NIFTY's list took 1.9 s on the first call and 0.12 to 0.25 s on the next five.
- **One thing about the data that nobody knew.** FYERS adjusts a stock's cash candles for splits and bonuses, and not the futures or options that had expired before one. So before a split a stock's cash price and its strikes are on different scales ([below](#fyers-adjusts-the-cash-candles-and-some-contracts)).

## How it was measured

The image `ssp-feed:1.6.1-dev.2020.gcc38d020d` (103 MB) ran as the real server, `ssp-check-e29-feed`, at the feed's own caps, with the archive, the store and the candle root read-only. `ssp-feed check` reports sizes and codes, not bodies, and has no database, so it could not answer for T13's values or for the stock lists.

```bash
docker run -d --rm --pull never --name ssp-check-e29-feed --network ssp-check-e29-net --user 10001:10001 \
  --read-only --cap-drop ALL --security-opt no-new-privileges:true --tmpfs /tmp:size=16m \
  --cpus 0.5 --memory 256m --memory-swap 256m -e MALLOC_ARENA_MAX=1 -e MALLOC_MMAP_THRESHOLD_=131072 \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro -v /srv/backup/market_data_cache:/data/store:ro \
  --mount type=bind,source=/srv/data/DATA_DOWNLOADER/OHLC,target=/data/candles,readonly \
  -e SSP_FEED_BIND=127.0.0.1:47451 -e SSP_REQUIRE_ACCESS=false -e SSP_DEV_ACCESS_EMAIL=check \
  -e SSP_ARCHIVE_DIR=/data/archive -e SSP_CACHE_DIR=/data/store -e SSP_CANDLES_DIR=/data/candles \
  -e SSP_FEED_DATABASE_URL=postgres://postgres@ssp-check-e29-pg:5432/feed ssp-feed:1.6.1-dev.2020.gcc38d020d
```

- **The network** was internal, with no way out. A second container in the feed's own network namespace passed requests on, outside the feed's processor and memory.
- **The database** was a throwaway Postgres 17.11, one core, filled by `pg_dump` from the test stack's `source_days`, `risk_free_rates`, `market_sessions`, `special_sessions`, `lot_sizes` and `charge_rates`, with `source_days`' own indexes. The live database was not read. The test stack's sessions go back to 2018-10-01, and the live rows may not, so on live `partial` can be absent where it is present here.
- **The other side** is `tools.fyers.candles.decode` and `tools.fyers.chainfile.decode_chain`, on Python 3.14 beside the files. The bars, the sessions' ends, the Greeks and the listings were worked out in Python from the manual's words, and every field compared by value and type. One paise added to one expected close was reported as one difference.
- **Peak memory** is the process's `VmHWM`, set back before each request in the first run and left to run on in the second.
- **Cold** means that the candle files were dropped from the page cache first (`posix_fadvise`). The archive's were not.
- The FYERS top-up was downloading meanwhile, and replaces files by renaming. No file changed under the comparisons of the four days.

## Right

| What was compared | Candles | Values equal | Absent, and absent | Differ |
| --- | --- | --- | --- | --- |
| T13's 14 instruments on 2019-10-17, 2022-06-14, 2024-06-04 and 2026-12-18, at all eight timeframes, Greeks asked | 34,601 | 381,512 | 172,157 | 0 |
| The same days whole: every strike of up to five chains, every future (276 to 658; not those of three indices the API does not serve), every `-EQ` stock (1,272 to 2,385), 117 indices; at `1m`, with `15m`, `60m` and `1d` for some | 3,780,157 | 40,843,356 | 19,646,099 | 0 |
| Two expiry days, 2026-12-15 (NIFTY) and 2026-12-17 (SENSEX), at all eight | 465,398 | 6,243,817 | 1,203,264 | 0 |
| Seven odd days at all eight, for up to 48 instruments: the first chain day, two weekend sessions, two days with index minutes before 09:15, the year files' last day and the newest day | 193,652 | 2,491,402 | 607,358 | 0 |

The rows overlap: T13's instruments are also in the whole days. T13's 14 are NIFTY, SENSEX, India VIX, five stocks with `M&M`, two futures and four options with a stock's. One option on each of the last three days had no candle, and the feed gave none.

- **Around the close, December 2026.** Futures and options run to 15:44, and their last 60-minute bar is 15:15 to 15:45 with `partial` 1. NIFTY, SENSEX and the stocks run to 15:39, and that bar is 15:15 to 16:15 with `partial` absent. On its expiry day an index's option stops at 15:29, and its last 10-, 30- and 60-minute bars end at 15:30 with `partial` 1. The same day's future runs to 15:44. A 60-minute bar is not answered for `to` 15:40 and is for 15:45.
- **Day candles.** The year files answer from 1998-05-04 (NIFTY) and 1997-12-17 (`M&M`) to 2026-12-02 with `built` 0; the 13 days after are built from minutes. NIFTY's 2024-06-04 closes at the NSE's 21,884.50.
- **The chain at a minute.** 433 chains of NIFTY, BANKNIFTY, SENSEX, `M&M` and RELIANCE on six days at up to ten times: 225,118 values equal, and 12,504 legs without a candle empty. 7,176 legs carry FYERS' own IV and Greeks. 10,994 carry a computed IV and delta, each marked: repriced independently at the feed's IV they give the close to 2 × 10⁻¹¹ rupees and the delta to 2 × 10⁻¹⁶. Where it has none it says why: 584 `under_intrinsic`, 206 `expired`, and 4,140 of the stocks' `not_computed`. Before the first minute's close, or on a day with no chain, 114 requests gave `404 no_data`.
- **Listings, against the folders and headers.** `instruments`: 35 underlying-days and 7 expiries, 3,669 contracts, each once. `days`: 10 spans, 2,451 rows. `indices`: 194, 117 with a key. `underlyings`: 6,104 entries' `minute_instruments` over three ranges. 10 lookups, refusals among them. Nothing differed.
- **The manual's client**, copied out of the manual by a script and run through an SSH tunnel on another computer: 18,504 rows of NIFTY's 2024 at 5 minutes in 0.6 s. Arrow, JSON and CSV hold the same values.
- **`ssp-feed check` with no network**, over the manual's examples, gave the statuses the manual states but one: the lookup of `EQ:NSE:M%26M` is `404` there, because the check has no database and so no stock lists. The server answers it.

**Shared names.** No name is held by an index and a stock (194 indices against the 2,423 stocks ever listed `-EQ` on 2,239 days), and none by an NSE and a BSE index. So `days`, which takes a name without its exchange, is never ambiguous today.

**Folder modes.** All 4,523 folders under `1MIN` and 203 under `1DAY` are 775, and all 821,906 and 2,065 files 664. None is unreadable to uid 10001, so the deploy's check has nothing to refuse.

## How long, and how much

Half a core. Times are the client's, compressed with gzip as `requests` asks. "First byte" is the slowest page's.

| Request | Pages | First byte, s | Whole, s | Rows | Plain bytes | Compressed | Peak, MiB |
| --- | --- | --- | --- | --- | --- | --- | --- |
| NIFTY, `1m`, 2018 to 2026, Arrow, cold | 31 | 0.13 | 2.6 | 830,059 | 80,668,088 | 15,617,334 | 40.0 |
| the same, warm | 31 | 0.08 | 2.0 | | | | 39.6 |
| the same, JSON, warm | 31 | 0.11 | 2.1 | | 159,173,651 | 22,452,907 | 42.3 |
| NIFTY, `5m`, 2024, Arrow, cold / warm | 1 | 0.25 / 0.11 | 0.3 / 0.1 | 18,504 | 1,801,032 | 371,275 | 35.8 |
| One stock, `1m`, 2024, Arrow, cold / warm | 4 | 8.5 / 8.6 | 28.8 / 28.9 | 92,520 | 8,716,192 | 1,809,722 | 45.5 |
| One stock, `1m`, 2026, Arrow, cold / warm | 4 | 10.4 / 10.5 | 33.6 / 33.5 | 89,805 | 8,460,192 | 1,709,280 | 45.5 |
| 100 stocks, `1m`, November 2026, Arrow, cold / warm | 27 | 0.5 / 0.4 | 9.3 / 8.6 | 719,500 | 71,043,288 | 11,172,991 | 47.4 |
| the same, JSON, warm | 27 | 0.5 | 9.2 | | 136,614,308 | 23,666,307 | 47.3 |
| One stock, `1d`, 1997 to 2026, cold / warm | 1 | 3.7 / 3.8 | 3.7 / 3.8 | 7,215 | 740,424 | 170,448 | 41.2 |
| NIFTY, `1d`, 1998 to 2026, cold / warm | 1 | 0.10 / 0.02 | 0.1 / 0.0 | 7,129 | 753,416 | 158,898 | 33.0 |
| An option over its life, `1m`, cold / warm | 1 | 0.25 / 0.06 | 0.3 / 0.1 | 1,875 | 224,968 | 47,401 | 39.2 |
| 100 options of 100 underlyings with Greeks, `1m`, December 2026, cold / warm | 25 | 2.3 / 2.1 | 36.5 / 28.3 | 500,355 | 80,968,840 | 5,517,896 | 57.7 |
| `M&M`'s chain at a minute, cold / warm | 1 | 0.02 / 0.00 | | 44 strikes | 7,989 | 2,091 | 33.0 |
| NIFTY's, Greeks computed, cold / warm | 1 | 0.03 / 0.02 | | 101 strikes | 30,926 | 8,823 | 39.8 |
| `instruments`, NIFTY, expiry 2024-06-06, cold / warm | 1 | 0.15 / 0.09 | | 196 | 48,594 | 1,871 | 39.4 |
| `instruments`, NIFTY, expiry 2026-12-15, cold / warm | 1 | **6.1 / 6.0** | | 218 | 64,928 | 2,238 | 39.9 |
| `instruments`, NIFTY, date 2026-12-18, warm | 1 | **5.8** | | 206 | 61,221 | 2,268 | 39.9 |
| `days` of `M&M` over 2024, cold / warm | 1 | 0.62 / 0.02 | | 249 | 26,110 | 1,399 | 33.0 |
| `underlyings`, every day, warm | 1 | 0.09 | | 2,431 | 2,215,263 | 133,181 | 39.7 |
| `indices`, warm | 1 | 0.00 | | 194 | 21,021 | 2,890 | 33.0 |

**At once:**

| Requests | Slowest first byte, s | Peak, MiB |
| --- | --- | --- |
| Two months of 100 stocks, JSON / Arrow | 1.2 / 1.1 | 59.1 / 58.6 |
| 100 options with Greeks for their week, and a month of 100 stocks, JSON | 0.7 | 58.3 |
| 50 stocks' five-level depth for a day from the archive (49 pages), and two months of 100 stocks, all JSON | 11.7 | **86.7** |

- **The longest page.** A stock first listed in late 2026, asked for from December 2017, makes the feed read nine years of files that do not hold it: four pages, their first bytes at 60.1, 60.0, 60.1 and 38.0 s, the first three with a cursor and no rows. Two such requests at once stayed at 60.0 to 60.3 s a page.
- **A fresh start** listed the indices after 5.6 s and marked the minutes after 8.3 s, at 27.5 MiB.
- **The container's own peak** (`memory.peak`) reads 256.8 MiB, because the kernel counts the files it keeps cached against the container and drops them when it needs room. No process in it was killed.

**Taken again.** The machine ran out of memory at 04:19 ([below](#not-checked-or-went-wrong)), after every figure above but the start's. The start, the listings and the heaviest requests were taken again from 04:25 with about 8 GB available. The sizes were the same and the times up to 40% longer, the processor being busier: one stock's 2024 took 36.5 s, 11.1 s to a first byte, and two months of 100 stocks at once peaked at 57.3 MiB.

## What differs from the plan

| The plan | Measured |
| --- | --- |
| One stock's year of minutes: about 20 s of processor to unpack, 40 s at half a core, and more to check each cell | 14.3 to 17.0 s of processor, 29 to 37 s in all, over 4 pages |
| A year of one index's minutes, about 15 MB of JSON | 17.8 MB, 2.5 MB compressed |
| Index and stock minutes end at 15:29 | from 2026-12-07 NIFTY's, BANKNIFTY's, SENSEX's and the stocks' end at 15:39; India VIX's still at 15:29 |
| Not known whether FYERS adjusts for splits and bonuses | it does, for the cash candles and for some contracts ([below](#fyers-adjusts-the-cash-candles-and-some-contracts)) |

The manual and the plan are corrected in this commit.

## FYERS adjusts the cash candles, and some contracts

**Corrected the same day.** This section first said that FYERS adjusts the cash candles alone. [The split check](../../../engine/reports/2026-12-24/stock-splits.md#1-what-the-files-hold) found more. A contract that had expired before the split keeps its old scale. One alive at the split can come adjusted, wholly or in part, by when it was downloaded: a future's prices and an option's strikes can be on the new scale. An option's prices never were, in any case seen. The figures below stand.

RELIANCE closed on 2024-10-25 at 1,328.00 in the cash candles and 2,656.85 in its October future. On 2024-10-28 the two were 1,334.15 and 1,333.55. The future's price halved that day and the cash candles' did not, so the cash candles before it are adjusted.

Each F&O stock's nearest future over its cash price at the day's last minute:

| Day | F&O stocks | Ratio outside 0.9 to 1.1 | Of them, the chain's own spot beyond its strikes |
| --- | --- | --- | --- |
| 2019-10-17 | 103 | 33 | 28 |
| 2020-09-16 | 103 | 30 | 27 |
| 2021-09-15 | 122 | 37 | 30 |
| 2022-06-14 | 132 | 36 | 33 |
| 2023-06-14 | 130 | 28 | 27 |
| 2024-06-04 | 134 | 24 | 22 |
| 2025-03-12 | 171 | 21 | 20 |
| 2025-09-17 | 188 | 9 | 9 |
| 2026-06-10 | 202 | 1 | 1 |
| 2026-12-18 | 218 | 0 | 0 |

- **What the feed answers there.** Each file's values, faithfully. But `chain?source=candles` for such a stock gives an adjusted `spot_paise` beside unadjusted strikes, and `atm±N` answers `404 no_data`, no strike being at the money: 27 of 27 requests for RELIANCE on 2019-10-17, 2022-06-14 and 2024-06-04.
- **A later split leaves a step.** The minute files keep the scale of the day they were downloaded. Of 2,388 stocks, SPAL and CHOICEIN step to a fifth and a half between 2026-12-02 and 2026-12-03, where the backfill ends and the top-up begins. SPAL's year file is on the new scale, so for 2026-12-02 the feed's `1m` ends at 993.00 and its `1d` at 198.86.
- **Not looked at here:** what a run on a stock's candles does with such a day. [The split check](../../../engine/reports/2026-12-24/stock-splits.md#2-what-a-run-does) did, the same day.

## Faults

1. **The slow listing.** `crates/ssp-feed/src/routes_listings.rs:151` asks `holdings::spans` (`crates/ssp-app/src/db/holdings.rs:8`) for the first and last days of every listed key, options included. Postgres tests each key against each of the 200 matrix records, unpacking the record each time: 5.5 to 5.7 s for 203 keys, and it grows with every trading day. No option is ever in a matrix record. Leaving option keys out asks for 4 keys instead of 206, which took 0.12 to 0.18 s. `crates/ssp-app/src/http/market_data.rs:258` has the same call for the dashboard.
2. **`atm±N` for a stock before a split** (`crates/ssp-core/src/feed/candle_chain.rs:164`), as above. What to do is a choice about the data, not a repair.
3. **Small.** The manual's `seconds` example names an option expiring on 2026-10-28, which that day's archived chain does not hold, so it answers a header and no rows.

## Not checked, or went wrong

- **A comparison script of this check itself used up the server's memory twice, at 04:19 and 04:20, and stopped the test stack's app and worker with it; everything after ran under a cap of 1 GiB.** It was the survey of the price scales, which kept whole decoded days. The live stack did not restart.
- **Thirteen days were compared candle by candle,** not every day. The long ranges were timed and counted, not compared.
- **Arrow and CSV** were compared with JSON on one request.
- **Nothing from outside:** Cloudflare, a service token and the feed's own Access check are T14's. Access was off here.
- **More than three requests at once,** and the queue's `429`, were not tried.
- **`tools.fyers days` was not run** (step 5): it writes to the candle folder. The server's copy of `tools/fyers` is one fix behind `main`: its `daybars.py` is `ef9dcad4`'s, without `8bbaebef`.

The outputs are in [e29-feed-evidence/](e29-feed-evidence/).

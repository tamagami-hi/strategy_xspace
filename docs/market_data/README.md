# The market data library

**What it is:** everything that reads, stores, identifies and serves archived market data, for strategies and other applications: tickvault's archive reader, the instrument keys and the scan records (the security-id registry until E9), the clock and guarded view, derived bars and warm-up, the replay store, the market data API (`ssp-feed`) and the FYERS candle reader. It holds no strategy logic and reads no ongoing capture (FEED-3, FEED-4). The built source is `archive`, `instrument`, `scan`, `market_table`, `calendar`, `exchange`, `tables`, `catalogue`, `clock`, `view`, `greeks`, `store` and `feed` in `ssp-core`, and `ssp-feed`; `candles` since D73, C1 and E1 ([architecture](../plans/next/architecture.md) §2).

**Its first rule is the platform's rule 4:** the archive under `/srv/data/DATA_DOWNLOADER/ARCHIVE` is tickvault's and is only ever read.

**Status (2026-12-24):** built; the market data API is not live yet. A1 to A3, B1 and B3 read and classify the archive, E9 names its instruments by key and keeps its scan records; B4's data part holds multi-source days and matrix views, derived bars, warm-up and exact clock controls ([its close](reports/2026-11-03/b4-data.md)); B2 is the replay store and B10 the market data API over finished archived days, each measured on `beonedge` ([B2's report](reports/2026-11-04/b2-store.md), [B10's](reports/2026-11-04/b10-feed.md)). The build log's sections are in `docs/records/buildlog.json` (`tally buildlog render --group market_data`). The FYERS candles are read by the replay, the simulator and `ohlc` and `hybrid` runs (D73, C1, E1, E4), and since [E29](../plans/next/board/e29-feed/README.md) by the API too ([checked over the real files](reports/2026-12-24/e29-feed.md)), which is built, not live and connected to no program. Stage B's gate is the operator's ([the report](../reports/2026-11-05/stage-b-gate.md)).

Store builds follow the close and, since D8, may run through the session unless the admin's market-hours hold is on (PRJ-6); a check may read the finished archive at any time (PRJ-10). tickvault's risk-free rate is kept but not used; the admin enters the repo rate (ENG-8). Derived bars are not broker candles. One archive ordering rule is shared by the simulator, the store and the API. **SRC-7 is built in A1:** a day with any schema-1 segment remains `axis_untrusted` whole, out of runs unless asked for; no axis is rebuilt. **Open questions** are in `docs/records/questions.json` (`tally question list`). Today's data belongs to the broker API in the operator's other applications, not this library.

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: the source (SRC), the replay store (CACHE), replay across days (REP), the instrument keys (SID), bars and candles (BAR), the market data API (FEED); BAR-1 and STRM-1 replaced on 2026-10-29; BAR-4 (the candle files) and FEED-3 (today's session) added the same day; SID-3 (the keys' spelling, as built) added on 2026-10-30; FEED-3 and FEED-4 replaced on 2026-10-31 (row 32: no live read). |
| [questions.md](questions.md) | Frozen at its import of 2026-11-04. None is open: row 28 was answered on 2026-11-03 (SRC-7: the schema-1 index days stay out of runs). Row 32 was answered on 2026-10-31 (FEED-3, FEED-4), row 29 on 2026-10-30 (SID-3), and rows 18, 19, 25 and 27 on 2026-10-29. |
| [build-log.md](build-log.md) | Frozen at its import of 2026-11-04; B2 and B10 are in `docs/records/buildlog.json`. What was built in the library, newest last: A1/A1a, A2/A2b, A3, B1 and B3; then [B4 DATA](build-log.md#b4-datas-part-the-view-clock-and-derived-bars-2026-11-03), its multi-source day/view, derived bars, warm-up and replay clock controls, the approved review/fixes and measured close evidence. |

### next/: not wholly built

| document | status | what it is for |
| --- | --- | --- |
| [instrument-keys-plan.md](next/instrument-keys-plan.md) | built in E9 (SID-8 to SID-10, REL-5, T1 `926ffb3` to T10 `487116b`); moves to `completed/` at E9's close | The instrument key (a packed value in memory, text everywhere else), a day's own slots, the scan records and the `market_scan` job that replaced the registry, keys in stored files, the API and the feed, and candles under the same keys. |
| [candles-plan.md](next/candles-plan.md) | built in D73, C1 and E1 to E4, but for `bars()` across days | What a backtest needs from candle files, the FYERS files' contract, and the `candles` reader and what reads it. |
| [dhan-candles-plan.md](next/dhan-candles-plan.md) | proposed 2026-12-21, checked 2026-12-24; not decided, not built | Minute candles from Dhan each night, written by market_data_dwndr in the same files as FYERS', for when FYERS Prime ends about 2 January 2027. |
| [feed-api-plan.md](next/feed-api-plan.md) | built in B10 (`36bd0d1` to `54c1326`), its candles in E29 (`c5e7c0d6` to `5173fe60`); stays until E29 is live | The API for other applications over finished archived days only: service-token authentication, per-kind routes, canonical sources, limits and examples; no growing-file tailer or broker request; [its manual](../manual/feed-api.md). |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [tickvault-archive.md](reference/tickvault-archive.md) | Where tickvault's files are and what is in them, byte by byte: framing, the index chain (schemas 1 and 2), the matrix files and their depth, prices of `0`, axis segments, the ordering rule, how test fixtures are made, sizes, and the mis-labelling tickvault's schema 2 fixed. A summary; tickvault's spec is the authority. |

### reports/: measured checks and findings

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-28 | [archive-survey.md](reports/2026-10-28/archive-survey.md) | The disks and their measured read speed, the archive's folders, counts, dates and permissions, decompression measured on one core, what that means for the replay store, the neighbours and the free port. |
| 2026-10-30 | [a1-decode.md](reports/2026-10-30/a1-decode.md) | A1's check: every index chain file decoded by `ssp-app check decode` and compared with tickvault's `scan_frames` (386 of 386 match); the 144 schema-1 days and the frames refused on 26 of them; the decode rate per day. |
| 2026-10-30 | [a2-register.md](reports/2026-10-30/a2-register.md) | A2's check: every index chain day registered by `ssp-app check register` (390 source-days, 10,863 ids, a 1,581,892-byte log) and reproduced by the rebuild check; the ids per underlying and kind with their first and last keys; the wall time; the container's `memory.peak` beside `VmHWM`. |
| 2026-10-31 | [b1-decode.md](reports/2026-10-31/b1-decode.md) | B1's check: every archive file, the 69 STOCKS and 57 INDICES_FnO matrix files among them, decoded by `ssp-app check decode` and compared with tickvault's `scan_frames` (518 of 518 match); the matrices' rows, futures and restarts per day; the decode rate per folder. |
| 2026-10-31 | [b3-register.md](reports/2026-10-31/b3-register.md) | B3's check: the whole archive registered by `ssp-app check register` from an empty registry (516 source-days on 69 dates, 12,614 ids, 3,522 attribute records, a 2,288,578-byte log) and reproduced by the rebuild check; the market table's 390 rows; the catalogue's 230 underlyings joined with tickvault's own reading of the 126 matrix headers; the wall time and `VmHWM`. |
| 2026-11-03 | [b4-data.md](reports/2026-11-03/b4-data.md) and [evidence index](reports/2026-11-03/b4-data/README.md) | DATA's scoped checklist, original review and approved focused follow-up, all retained assertion proofs, exact close/changed-code commands and coverage, current file inventory and provider-failure capture. No image or `beonedge` run was required. |
| 2026-11-04 | [b2-store.md](reports/2026-11-04/b2-store.md) | B2's targets on `beonedge` at each encoding, and the encoding chosen. |
| 2026-11-04 | [b10-feed.md](reports/2026-11-04/b10-feed.md) | B10's evidence on `beonedge`: every documented example from the archive and the store, `underlyings`, and the large requests. |
| 2026-11-05 | [signature.md](reports/2026-11-05/signature.md) and [its output](reports/2026-11-05/signature.json) | The signature plot on the whole archive, 44 sessions per index, by `ssp-app check signature`: what 1-second sampling of each index's spot carries, in plain words, with the command and the limits. |
| 2026-12-08 | [d74-rebuild-check.md](reports/2026-12-08/d74-rebuild-check.md) | D74's check: the admin registry check on the test stack (716 source-days reproduced, none withdrawn); `check register` on a copy of its registry, with BANKEX 2026-08-10 withheld by a separate bind-mounted folder, failing at that day without the list and reproducing 715 source-days with 1 taken as withdrawn with it; the previous release ignores the list. |
| 2026-12-24 | [e29-feed.md](reports/2026-12-24/e29-feed.md) and [its outputs](reports/2026-12-24/e29-feed-evidence/) | E29 T13: the market data API over the real candle files, 50 million values against the Python decoder, how long and how much memory each request takes, and that FYERS adjusts stocks' cash candles for splits and bonuses; which contracts it adjusts too is in the engine's [split check](../engine/reports/2026-12-24/stock-splits.md). |
| 2026-12-25 | [dhan-and-fyers-futures.md](reports/2026-12-25/dhan-and-fyers-futures.md) | January 2027's future on the days FYERS cannot give yet, from Dhan and from FYERS minute by minute: closes equal in 97.5% to 99.9%, each day's high, low, last price and volume equal (SRC-32) |
| 2026-12-25 | [whole-conversion.md](reports/2026-12-25/whole-conversion.md) | E32 T7: every raw download converted, 443,291 day files; read by the app without a refusal, 78 compared with the raw answers and none wrong, the market scan's cost, and the install on the server |
| 2026-12-25 | [left-stocks-and-coarser-files.md](reports/2026-12-25/left-stocks-and-coarser-files.md) | E32 T4 to T6 tried on `beonedge`: the day files of the stocks that left F&O, December's `EQUITY` days with the listings since the run date, the coarser steps and the months, each against FYERS' raw answers; what the coarser answers are; the queue that converts what it downloads. |
| 2026-12-25 | [futures-own-candles.md](reports/2026-12-25/futures-own-candles.md) | E32 T9 and T10: an expired future asked whole, how many on which day, and which answer the writers use; `FUTURES` of September to November 2026 without other contracts' candles, compared value by value, and how to put it in place and undo it; FYERS' live futures checked against the contract that held their rank, 13.6 million minutes; what else the futures' answers showed. |
| 2026-12-25 | [fno-files.md](reports/2026-12-25/fno-files.md) | E32 T1 to T3: the wide `FNO` files and MCX's, written from the raw answers in trials and compared cell by cell; their speed, memory and size; `unconverted` on the real log; and the live futures of `FUTURES` that hold other contracts' candles for two months of 2026. |

### completed/: built

| document | status | what it is for |
| --- | --- | --- |
| [replay-store-plan.md](completed/replay-store/replay-store-plan.md) | built in B2 (`e66f464` to `80ed097`, measured in `e4f5445`) | The columnar store, its encoding, manifest and publication, the reader and archive fallback, the budget and eviction, `registry_check` and the market table, and the targets as measured. |
| [security-id-plan.md](completed/security-id/security-id-plan.md) | built in A2, B3 and E4 T3; retired in E9 (SID-8), the registry removed | The dense `u32` ids and the append-only registry file the code used until E9; kept as history. |

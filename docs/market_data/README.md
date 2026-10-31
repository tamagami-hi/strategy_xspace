# The market data library

**What it is:** everything that reads, stores, identifies and serves market data, for every strategy and every other application to use: the reader for tickvault's archive and for its live files of today, the replay store under `/srv/backup/market_data_cache`, the security-id registry, the reader for the broker candles tickvault will download, and the market data API (`ssp-feed`). It holds no strategy's logic. The source mirrors it: the `archive`, `registry`, `store`, `candles`, `calendar` and `feed` modules of `crates/ssp-core`, with `exchange` (the one exchange classifier) and `catalogue` (what can be backtested) from A3, and the `crates/ssp-feed` service ([architecture](../plans/next/architecture.md) §2).

**Its first rule is the platform's rule 4:** the archive under `/srv/data/DATA_DOWNLOADER/ARCHIVE` is tickvault's and is only ever read.

**Status (2026-10-31):** built so far: the `ssp-feed` skeleton, its configuration, `GET /health` and its image (A0, [the platform's build log](../plans/build-log.md)); and A1, the reader of the archive's index chain files (`ssp-core::archive`: both schemas, `.pN` segments merged by the one timestamp rule, streaming zstd, malformed frames refused, schema-1 days marked `axis_untrusted`) with `ssp-app check decode`, which on 2026-10-30 decoded all 386 index chain files on `beonedge` in agreement with tickvault's own scan ([build log](build-log.md) A1); and A2 (2026-10-30), the registry and the calendar for index chains: `ssp-core::registry` (keys spelled as [security-id-plan](next/security-id-plan.md) §2, dense ids from 1, the append-only `registry.v1.log` with CRC-32C records and a golden copy, registration in archive order with the rebuild check), `ssp-core::calendar` (days, expiries, DTE, axis trust, whether either exchange's session is open) and `ssp-app check register`, which on 2026-10-30 registered all 390 index chain days on `beonedge`, its rebuild check reproducing the registry ([build log](build-log.md) A2); and A3 (2026-10-31), the `data` track's first milestone of [parallel-build](../plans/next/parallel-build.md): `ssp-core::exchange`, the one exchange classifier, and the admin tables' rows; the underlyings named by their folders, an index with no classifier row registered as `unclassified`; the SENSEX fixture day and the second golden registry; `DayColumns`, a day held as the columns a run reads, with the clock, the view and Greeks over it; each registered day's row of the market table; and `ssp-core::catalogue`, what can be backtested ([build log](build-log.md) A3); and B1 (2026-10-31), the reader of the stock and index F&O matrices (headers, frames with their five depth levels, `.pN` segments merged by the one timestamp rule), with `ssp-app check decode` over them ([build log](build-log.md) B1). Decided and planned:
- the catalogue's routes in both APIs, A6's and B10's (the platform's PRJ-9, 2026-10-30; [security-id-plan](next/security-id-plan.md) §2 and §3, [feed-api-plan](next/feed-api-plan.md) §4);
- the replay store's form and budget (CACHE-2, CACHE-3);
- the security-id scheme and the keys' spelling (SID-2, SID-3);
- candles from tickvault, stored one file per day, with the reader built once tickvault has written them (BAR-2, BAR-4);
- the market data API, which serves and streams today's session from tickvault's live files (FEED-1 to FEED-3).

The store is built only after the market closes (the platform's PRJ-6). tickvault's risk-free rate is kept but not used; the admin enters the repo rate (the engine's ENG-8). Today's OHLC is derived from the live seconds in memory only, never saved (FEED-4). One rule orders and de-duplicates frames for the store, the simulator and the API alike. **Open: row 28,** the schema-1 index days, whose header axis is known to mis-label strikes; meanwhile they are `axis_untrusted`, left out of runs unless named.

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: the source (SRC), the replay store (CACHE), replay across days (REP), security ids (SID), bars and candles (BAR), the market data API (FEED); BAR-1 and STRM-1 replaced on 2026-10-29; BAR-4 (the candle files) and FEED-3 (today's session) added the same day; SID-3 (the keys' spelling, as built) added on 2026-10-30; FEED-3 and FEED-4 replaced on 2026-10-31 (row 32: no live read). |
| [questions.md](questions.md) | Row 28: the schema-1 index days (`axis_untrusted` meanwhile). Row 32 was answered on 2026-10-31 (FEED-3, FEED-4), row 29 on 2026-10-30 (SID-3), and rows 18, 19, 25 and 27 on 2026-10-29. |
| [build-log.md](build-log.md) | What was built in the library, newest last: A1, the archive reader for index chains; A1a, its review's corrections; A2, the registry and the calendar; A2b, the scope's plan for the library (the classifier, the names, the SENSEX fixture day); A3, the classifier, `DayColumns`, the clock, the view, Greeks, the market table's rows and the catalogue; B1, the reader of the stock and index F&O matrices. |

### next/: decided, not built or partly built

| document | status | what it is for |
| --- | --- | --- |
| [replay-store-plan.md](next/replay-store-plan.md) | decided 2026-10-29 (CACHE-2, CACHE-3); corrected 2026-10-30 for the memory budget per run | Why a raw decompressed cache would be slower than the archive on this disk; each day decoded once into columns by security on the 1-second grid; uncached days replayed straight from the archive, with the next day prefetched; builds only after the close; each frame's own time kept; schema-1 days flagged; `registry_check` registering every day and writing the per-day market table the analytics read, whatever the budget; the admin's budget; targets to measure. |
| [security-id-plan.md](next/security-id-plan.md) | decided 2026-10-29 (SID-2); corrected and partly built 2026-10-30 (A2, index chains), its keys' spelling confirmed the same day (SID-3), and corrected again for the platform's PRJ-9 (the classifier, names from the archive, the golden registries' rules and the SENSEX day), built in A3 (2026-10-31) | The canonical key of every index, option, future and stock; dense `u32` ids in a fully defined order of first appearance, never reused, kept in an append-only, versioned registry file; one canonical source per id; a day record per source file (tickvault's rate kept, never used; schema-1 days flagged); today's new keys registered after the close; subscribing by id or by query; candles mapped to the same keys. |
| [candles-plan.md](next/candles-plan.md) | decided 2026-10-29 (BAR-2, BAR-4); not built until tickvault has written the files | What a backtest needs from tickvault's broker candles, the file contract (one file per instrument and trading day), and the `candles` reader to be built against the real files. |
| [feed-api-plan.md](next/feed-api-plan.md) | decided 2026-10-29 (FEED-1 to FEED-4); corrected 2026-10-30 for the platform's PRJ-9 (`GET /api/feed/v1/underlyings`, the role's four tables) | The market data API for the operator's other applications: authentication by service token, every route and the fields per instrument kind, today's session read from tickvault's live files under the archive's ordering rule and streamed over server-sent events, the handover to the archive after the close, limits, caching, examples; the manual to be. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [tickvault-archive.md](reference/tickvault-archive.md) | Where tickvault's files are and what is in them, byte by byte: framing, the index chain (schemas 1 and 2), the matrix files and their depth, prices of `0`, axis segments, the ordering rule, how test fixtures are made, sizes, and the mis-labelling tickvault's schema 2 fixed. A summary; tickvault's spec is the authority. |

### reports/: what the VPS showed

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-28 | [archive-survey.md](reports/2026-10-28/archive-survey.md) | The disks and their measured read speed, the archive's folders, counts, dates and permissions, decompression measured on one core, what that means for the replay store, the neighbours and the free port. |
| 2026-10-30 | [a1-decode.md](reports/2026-10-30/a1-decode.md) | A1's check: every index chain file decoded by `ssp-app check decode` and compared with tickvault's `scan_frames` (386 of 386 match); the 144 schema-1 days and the frames refused on 26 of them; the decode rate per day. |
| 2026-10-30 | [a2-register.md](reports/2026-10-30/a2-register.md) | A2's check: every index chain day registered by `ssp-app check register` (390 source-days, 10,863 ids, a 1,581,892-byte log) and reproduced by the rebuild check; the ids per underlying and kind with their first and last keys; the wall time; the container's `memory.peak` beside `VmHWM`. |
| 2026-10-31 | [b1-decode.md](reports/2026-10-31/b1-decode.md) | B1's check: every archive file, the 69 STOCKS and 57 INDICES_FnO matrix files among them, decoded by `ssp-app check decode` and compared with tickvault's `scan_frames` (518 of 518 match); the matrices' rows, futures and restarts per day; the decode rate per folder. |

`completed/` takes this group's plans once they are built.

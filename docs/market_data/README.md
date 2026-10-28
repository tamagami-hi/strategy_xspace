# The market data library

**What it is:** everything that reads, stores, identifies and serves market data, for every strategy and every other application to use: the reader for tickvault's archive, the replay store under `/srv/backup/market_data_cache`, the security-id registry, the reader for the broker candles tickvault will download, and the market data API (`ssp-feed`). It holds no strategy's logic. The source mirrors it: the `archive`, `registry`, `store`, `candles`, `calendar` and `feed` modules of `crates/ssp-core`, and the `crates/ssp-feed` service ([architecture](../plans/next/architecture.md) §2).

**Its first rule is the platform's rule 4:** the archive under `/srv/data/DATA_DOWNLOADER/ARCHIVE` is tickvault's and is only ever read.

**Status (2026-10-29):** nothing built. The archive is surveyed and measured and its format summarised; the replay store's form and budget, the security-id scheme, candles from tickvault and the market data API are decided (CACHE-2, CACHE-3, SID-2, BAR-2, FEED-1) and planned. Open: the candle files' layout (row 18), today's data in the API (row 19), and the provenance of tickvault's risk-free rate (row 25).

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: the source (SRC), the replay store (CACHE), replay across days (REP), security ids (SID), bars and candles (BAR), the market data API (FEED); BAR-1 and STRM-1 replaced on 2026-10-29. |
| [questions.md](questions.md) | Rows 18, 19 and 25: the candle files' layout, today's data in the API, the risk-free rate's provenance. |
| [build-log.md](build-log.md) | What was built in the library, newest last. Empty until the first milestone. |

### next/: decided, not built

| document | status | what it is for |
| --- | --- | --- |
| [replay-store-plan.md](next/replay-store-plan.md) | decided 2026-10-29 (CACHE-2, CACHE-3) | Why a raw decompressed cache would be slower than the archive on this disk; each day decoded once into columns by security on the 1-second grid; uncached days replayed straight from the archive with the next day prefetched; the admin's budget; targets to measure. |
| [security-id-plan.md](next/security-id-plan.md) | decided 2026-10-29 (SID-2) | The canonical key of every index, option, future and stock; dense `u32` ids assigned in archive order, never reused, kept in a durable registry; subscribing by id or by query; candles mapped to the same keys. |
| [candles-plan.md](next/candles-plan.md) | decided 2026-10-29 (BAR-2); the layout waits on row 18 | What a backtest needs from tickvault's broker candles, the file contract proposed to tickvault, and the `candles` reader. |
| [feed-api-plan.md](next/feed-api-plan.md) | decided 2026-10-29 (FEED-1, FEED-2) | The market data API for the operator's other applications: authentication by service token, every route, limits, caching, examples; the manual to be. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [tickvault-archive.md](reference/tickvault-archive.md) | Where tickvault's files are and what is in them, byte by byte: framing, the index chain (schemas 1 and 2), the matrix files, axis segments, sizes, and the mis-labelling tickvault's schema 2 fixed. A summary; tickvault's spec is the authority. |

### reports/: what the VPS showed

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-28 | [archive-survey.md](reports/2026-10-28/archive-survey.md) | The disks and their measured read speed, the archive's folders, counts, dates and permissions, decompression measured on one core, what that means for the replay store, the neighbours and the free port. |

`completed/` takes this group's plans once they are built.

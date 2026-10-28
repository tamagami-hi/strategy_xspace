# The market data library

**What it is:** everything that reads, stores, identifies and streams market data, for every strategy to use: the reader for tickvault's archive, the replay store under `/srv/backup/market_data_cache`, the security-id registry, the bars built from the 1-second grid, and the live stream. It holds no strategy's logic. The source mirrors it: `src/market_data/` when it is built.

**Its first rule is the platform's rule 4:** the archive under `/srv/data/DATA_DOWNLOADER/ARCHIVE` is tickvault's and is only ever read.

**Status (2026-10-28):** nothing built. The archive is surveyed and measured, its format summarised, and the replay store and the security ids are proposed for the operator's review.

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: the source (SRC), the replay store (CACHE), replay across days (REP), security ids (SID), bars (BAR), the stream (STRM). |
| [questions.md](questions.md) | Rows 9 to 17: the store's form and budget, the day's grid, bar rules, the id scheme, the older engine's data, instrument masters, the historical folders, the two spot sources. |
| [build-log.md](build-log.md) | What was built in the library, newest last. Empty until phase 1. |

### next/: decided or open, not built

| document | status | what it is for |
| --- | --- | --- |
| [replay-store-plan.md](next/replay-store-plan.md) | proposed 2026-10-28; rows 9 to 13 and 17 | Why a raw decompressed cache would be slower than the archive on this disk; decode each day once into columns by security on the 1-second grid; replay uncached days straight from the archive and prefetch the next day; the budget; targets to measure. |
| [security-id-plan.md](next/security-id-plan.md) | proposed 2026-10-28; rows 13, 15 and 17 | The canonical key of every index, option, future and stock; dense `u32` ids assigned in archive order, never reused, kept in a durable registry; subscribing by id or by query. |

### reference/: facts from outside

| document | what it covers |
| --- | --- |
| [tickvault-archive.md](reference/tickvault-archive.md) | Where tickvault's files are and what is in them, byte by byte: framing, the index chain (schemas 1 and 2), the matrix files, axis segments, sizes, and the mis-labelling tickvault's schema 2 fixed. A summary; tickvault's spec is the authority. |

### reports/: what the VPS showed

| day | report | what it covers |
| --- | --- | --- |
| 2026-10-28 | [archive-survey.md](reports/2026-10-28/archive-survey.md) | The disks and their measured read speed, the archive's folders, counts, dates and permissions, decompression measured on one core, what that means for the replay store, the neighbours and the free port. |

`completed/` takes this group's plans once they are built.

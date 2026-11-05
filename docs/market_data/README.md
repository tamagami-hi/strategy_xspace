# The market data library

**What it is:** everything that reads, stores, identifies and serves archived market data, for strategies and other applications: tickvault's archive reader, the security-id registry, the clock and guarded view, derived bars and warm-up, and the planned replay store, broker-candle reader and market data API (`ssp-feed`). It holds no strategy logic and reads no ongoing capture (FEED-3, FEED-4). The built source is `archive`, `registry`, `calendar`, `exchange`, `tables`, `catalogue`, `clock`, `view` and `greeks` in `ssp-core`, plus the `ssp-feed` skeleton; `store`, `candles` and `feed` remain later work ([architecture](../plans/next/architecture.md) §2).

**Its first rule is the platform's rule 4:** the archive under `/srv/data/DATA_DOWNLOADER/ARCHIVE` is tickvault's and is only ever read.

**Status (2026-11-03):** A1–A3, B1 and B3 are built ([build log](build-log.md)): archive decoding, registry/calendar, classified underlyings and catalogue, shared chain columns and Greeks, then matrix decoding and registration. The `ssp-feed` skeleton and `/health` are A0's ([platform log](../plans/build-log.md)). **B4's DATA part is built:** multi-source days and matrix views under B3's ids, derived bars, guarded warm-up and exact one-day clock seek/speed controls ([DATA close](reports/2026-11-03/b4-data.md)). The simulator plan stays in `next/`: ENGINE's fills/runs and PRODUCT's replay sessions remain unfinished; overall B4 and Stage B are not closed.

Next on handoff, not built here:
- B2, the replay store's form and budget (CACHE-2, CACHE-3), filling the same guarded chain/matrix day forms;
- candles from tickvault, stored one file per day, with the reader built once tickvault has written them (BAR-2, BAR-4);
- B10, the market data API over finished archived days only, including the catalogue route (FEED-1 to FEED-4, PRJ-9).

Store builds stay after the close (PRJ-6). tickvault's risk-free rate is kept but not used; the admin enters the repo rate (ENG-8). Derived bars are not broker candles. One archive ordering rule is shared by the simulator and the planned store/API. **SRC-7 is decided and already built in A1:** a day with any schema-1 segment remains `axis_untrusted` whole, out of runs unless asked for; no axis is rebuilt. **No question is open; the next number is 36.** Today's data belongs to the broker API in the operator's other applications, not this library.

Its decisions are in [decisions.md](decisions.md), its open questions in [questions.md](questions.md), its build log in [build-log.md](build-log.md). The platform's decisions, with the map of every group's file, are in [plans/decisions.md](../plans/decisions.md).

## Documents

| document | what it covers |
| --- | --- |
| [decisions.md](decisions.md) | The library's decisions: the source (SRC), the replay store (CACHE), replay across days (REP), security ids (SID), bars and candles (BAR), the market data API (FEED); BAR-1 and STRM-1 replaced on 2026-10-29; BAR-4 (the candle files) and FEED-3 (today's session) added the same day; SID-3 (the keys' spelling, as built) added on 2026-10-30; FEED-3 and FEED-4 replaced on 2026-10-31 (row 32: no live read). |
| [questions.md](questions.md) | None is open: row 28 was answered on 2026-11-03 (SRC-7: the schema-1 index days stay out of runs). Row 32 was answered on 2026-10-31 (FEED-3, FEED-4), row 29 on 2026-10-30 (SID-3), and rows 18, 19, 25 and 27 on 2026-10-29. |
| [build-log.md](build-log.md) | What was built in the library, newest last: A1/A1a, A2/A2b, A3, B1 and B3; then [B4 DATA](build-log.md#b4-datas-part-the-view-clock-and-derived-bars-2026-11-03), its multi-source day/view, derived bars, warm-up and replay clock controls, the approved review/fixes and measured close evidence. |

### next/: decided, not built or partly built

| document | status | what it is for |
| --- | --- | --- |
| [replay-store-plan.md](next/replay-store-plan.md) | decided 2026-10-29 (CACHE-2, CACHE-3); archive-backed day interfaces built by B4 DATA, store still B2 | The columnar store, shared chain/matrix day forms and budget, archive fallback, after-close builds, timestamps and SRC-7 flags, registration and market rows, eviction and targets still to measure. |
| [security-id-plan.md](next/security-id-plan.md) | decided 2026-10-29 (SID-2); corrected and partly built 2026-10-30 (A2, index chains), its keys' spelling confirmed the same day (SID-3), and corrected again for the platform's PRJ-9 (the classifier, names from the archive, the golden registries' rules and the SENSEX day), built in A3 (2026-10-31), and for the matrices in B3 (2026-10-31: stocks, futures, both index spots, the Kite tokens and lot sizes as attributes) | The canonical key of every index, option, future and stock; dense `u32` ids in a fully defined order of first appearance, never reused, kept in an append-only, versioned registry file; one canonical source per id; a day record per source file (tickvault's rate kept, never used; schema-1 days flagged); today's new keys registered after the close; subscribing by id or by query; candles mapped to the same keys. |
| [candles-plan.md](next/candles-plan.md) | decided 2026-10-29 (BAR-2, BAR-4); not built until tickvault has written the files | What a backtest needs from tickvault's broker candles, the file contract (one file per instrument and trading day), and the `candles` reader to be built against the real files. |
| [feed-api-plan.md](next/feed-api-plan.md) | FEED-3/FEED-4 replaced 2026-10-31; archive-only plan correction published 2026-11-03; B10 unbuilt | The API for other applications over finished archived days only: service-token authentication, per-kind routes, canonical sources, limits, caching and examples; no growing-file tailer or broker request; its manual still to build. |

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
| 2026-11-05 | [signature.md](reports/2026-11-05/signature.md) and [its output](reports/2026-11-05/signature.json) | The signature plot on the whole archive, 44 sessions per index, by `ssp-app check signature`: what 1-second sampling of each index's spot carries, in plain words, with the command and the limits. |

`completed/` takes this group's plans once they are built.

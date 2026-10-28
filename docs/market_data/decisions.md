# The market data library: decisions

**What the operator has decided about reading, storing, identifying and streaming market data.** The rules of keeping this file are [the platform's](../plans/decisions.md): only the operator decides; an agent records it the same day; a changed row takes the old row's place and the old one moves to "Replaced"; "build" marks a choice the build made that stands until the operator overrules it. Open questions are in [questions.md](questions.md).

## Decided

| id | decision | since | status |
| --- | --- | --- | --- |
| SRC-1 | **The data comes from tickvault (`market_data_dwndr`),** the downloader already running on the VPS, which saves `.bin` files and compresses them with zstd level 17. They live under `/srv/data/`: verified 2026-10-28 at `/srv/data/DATA_DOWNLOADER/ARCHIVE` ([survey](reports/2026-10-28/archive-survey.md) §2). | the operator, 2026-10-28 | source surveyed; nothing built |
| SRC-2 | **A reader designed for this application,** for speed: "a high speed specifically tailored designed for this application reader." It reads tickvault's format as [tickvault-archive.md](reference/tickvault-archive.md) summarises it, in Rust. | the operator, 2026-10-28 | decided, not built: plan phase 1 |
| SRC-3 | **The compressed files are never removed:** "directly decompress them without removing the compressed files." The archive is read-only to this project (RULES.md rule 4) and mounted read-only. | the operator, 2026-10-28 | in force in the compose file and the release scripts (phase 0) |
| SRC-4 | **The app reads the archive as uid 10001.** The archive's files are uid 10001 mode 0600, unreadable by the `beonedge` user, so the container runs as that uid (`paths.json` `.data.uid`) rather than the archive's permissions being changed. | build, 2026-10-28 | in force in the compose file (phase 0) |
| CACHE-1 | **Decompressed data is cached in `/srv/backup/market_data_cache`,** a folder to be created for it. Its form (the raw decompressed `.bin`, or a store decoded by security) and its budget are open: rows 9 and 10, and the [replay store plan](next/replay-store-plan.md). | the operator, 2026-10-28 | the path is in `paths.json`; the folder is not made yet (needs the operator's sudo) |
| REP-1 | **A day and then many days are traversed fast enough not to feel stuck or late:** about 23,300 seconds a day (row 11), day after day. The targets proposed in the [replay store plan](next/replay-store-plan.md) §4 are measured in phase 2. | the operator, 2026-10-28 | decided, not built: phases 2 and 3 |
| SID-1 | **Every element gets a security id of our own,** mapped "like how api subscription to brokers like dhan and zerodha does." The scheme is proposed in [security-id-plan.md](next/security-id-plan.md) (row 13). | the operator, 2026-10-28 | decided, not built: phase 2 |
| BAR-1 | **Backtests also run on OHLC data of various timeframes,** "like 1 min, 3 min, 5 min, etc.", beside the second-by-second snapshots. How bars are built is row 12. | the operator, 2026-10-28 | decided, not built: phase 3 |
| STRM-1 | **The platform streams market data.** The source of a live stream is row 6 ([the platform's questions](../plans/questions.md)). | the operator, 2026-10-28 | decided, not built: phase 6 |

## Replaced

None yet.

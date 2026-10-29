# The replay store: a plan

**Status: proposed 2026-10-28 by the planning agent; its form decided by the operator 2026-10-29 (CACHE-2: columns by security; CACHE-3: the budget is the admin's setting), with rows 11, 12, 13 and 17 answered the same day (REP-2, BAR-2, BAR-3, SID-2, SRC-6). Later the same day the operator ruled out backtesting while the market is open, so the store is built only after the close (the platform's PRJ-6). The risk-free rate became the admin's entry, not tickvault's (the engine's ENG-8). Nothing is built.** It answers CACHE-1 to CACHE-3 and REP-1 ([decisions.md](../decisions.md)). Every number below is either measured (the [2026-10-28 survey](../reports/2026-10-28/archive-survey.md)) or marked as a target to be measured.

## 1. What the operator asked for

> "directly decompress them without removing the compressed files and caching them in the /srv/backup/market_data_cache … map each element like with a security id of our own like how api subscription to brokers like dhan and zerodha does … traversing through 23300 seconds of market data for a single day followed by multiple days is fast enough that it doesn't feels stuck or late."

So: the archive stays as it is (SRC-1, RULES.md rule 4); a cache under `/srv/backup/market_data_cache`; every instrument addressed by an id of our own ([security-id-plan.md](security-id-plan.md)); a day and then many days replayed without a visible stall.

## 2. Why not a cache of the raw `.bin`

The measurements say a raw cache on this disk would be **slower than the archive it caches**. `/srv/backup` is a rotational disk that read 98–193 MB/s cold. One STOCKS day is 5.83 GB raw, so 31–60 s to read back. The same day is 213 MB in the archive (1–2 s to read) plus 2.5 s to decompress on one core. An index day is 585 MB raw (3–6 s) against 26 MB compressed (0.3 s to decompress). The raw cache would also cost roughly 250–490 GB for the 68 days held today, and up to about 9.5 GB more each trading day.

The cost is not decompression. It is the **shape** of the data. A raw frame holds every instrument of the file, so a strategy that needs NIFTY's spot and ten strikes still decodes all 101 strikes × 31 vectors, every second. A STOCKS strategy on five names still decodes 200 names × 4 legs × 41 columns.

## 3. The proposal: decode once into columns by security

**Transcode** each archived file once into a per-day store laid out the way a replay reads it:

```
/srv/backup/market_data_cache/
  v1/                                   format version (rule 9: the release before must read it, or rebuild)
    manifest.json                       per day: sources, their size and mtime, built_at, last_replayed_at, bytes
    2026-10-28/
      grid.bin                          the day's captured seconds (u32 seconds since 00:00 IST), and gaps
      index/NIFTY/                      one folder per source file (segments merged)
        securities.bin                  the security ids present that day, each with its presence bitmap
        ltp.col  bid.col  ask.col …     one file per field: blocks of B seconds × the securities present,
                                        each block compressed (LZ4 or zstd level 1), an offset table at the end
      stocks/  index_fno/
  .building/                            a day under construction; renamed into place when complete
```

- **Read by mmap**, block by block. Inside a block a security's values are contiguous, so one security's field for a block is one slice. A strategy subscribed to 20 securities and 4 fields reads 80 slices per block, and nothing else.
- **A chain at one second** (the dashboard's option-chain view) reads one value per security from the blocks that hold that second. The decoded block stays in memory while the cursor is inside it.
- **Absent is absent.** A strike outside the day's window at some second has its bit clear in the presence bitmap. It is never a zero (RULES.md rule 5). A second tickvault did not capture is a gap in `grid.bin`.
- **Prices stay integer paise**, as the archive has them. Rupees exist only at the edge: the API, the dashboard, a strategy's report.
- **Built atomically.** A day is written under `.building/` and renamed into `v1/` once every file is complete and its counts match the source scan. A crash leaves no half-day for the reader.
- **Rebuilt when the source changes.** The manifest records each source file's size and mtime, and a mismatch drops the day. The archive is never touched.

### Never waiting for a transcode

- **An uncached day replays straight from the archive**, decoded as a stream (0.3 s for an index day, 2.5 s for STOCKS, on one core). Its transcode is queued, runs alongside on a capped worker (after the close, if the session is open), and is used from the next replay on.
- **Builds run after the close** (the platform's PRJ-6). `transcode` and `registry_check` are jobs like any other, and no job runs during the F&O session in force on a trading day. A day replayed without a strategy during the session (viewing, not backtesting) is read straight from the archive, and its transcode waits in the queue until the close. A build still running at the open is stopped and queued again; a half-built day under `.building/` is discarded, never used.
- **Today is not in the store.** While tickvault captures it, today exists only as its live raw files, which the market data API reads ([feed-api-plan](feed-api-plan.md) §5, FEED-3). After the close, once tickvault has archived it, today is transcoded like any other day.
- **A multi-day replay prefetches.** While day *d* replays, day *d + 1* is decoded (or transcoded) on another core, so crossing midnight costs nothing visible (REP-1).
- **The budget** (CACHE-3) is the admin's setting (`cache_budget_gib`, seeded from `SSP_CACHE_BUDGET_GIB`, changed on the admin's storage page). The operator accepts up to about 1.5 TB of `/srv/backup`; the disk's read speed, not its size, is the limit. It is enforced per whole day, least recently replayed first, and lowering it evicts at once. A day in use is never evicted. With no budget set, the store is unconfigured and every day replays straight from the archive.

### The per-day market table

`transcode` also writes one row per day to `/app/data/market/daily/<UNDERLYING>.parquet`, in the app's data volume rather than the evictable store, so a day evicted from the store keeps its row. Each row holds:
- the spot's open and close (paise);
- India VIX's open and close (×100);
- the day's realised volatility of the spot, from its 1-minute returns;
- the ATM IV at the session times the [analytics plan](../../engine/next/analytics-plan.md) names.

The Python analytics read this table (regimes, volatility clustering, IV against realised volatility). They never read the archive or the store ([analytics-worker](../../engine/next/analytics-worker.md), the engine's PY-2). A value not captured is null, never `0` (rule 5). The ATM IV uses the admin's risk-free rate in force that day (ENG-8), is null on a day with none, and is rewritten for the days a changed rate covers.

## 4. Targets, to be measured in phase 2

Proposals, labelled `-unverified` until measured on `beonedge` with the command recorded (rule 19):

| Operation | Target |
| --- | --- |
| seek to any second of a stored day | under 50 ms |
| replay a stored index day, all ~23,100 s, a no-op strategy, 20 securities | under 0.5 s |
| first replay of an index day not yet stored | under 1 s (the decode measured 0.3 s) |
| cross from one stored day to the next during a replay | no pause a person can see (under 100 ms) |
| transcode one STOCKS day on one capped core | under 30 s, and never during the F&O session in force on a trading day (PRJ-6) |

## 5. Choices left to the build, measured before they are fixed

- **Block length *B*:** 1,024 s or 3,600 s. Smaller blocks seek faster; larger ones compress better.
- **Codec:** LZ4 against zstd level 1, by decode speed on this CPU and size on this disk.
- **The orientation inside a block,** by security or by second, chosen by the measured cost of the two reads that matter: one security over a day, and every security at one second.

## 6. What it does not do

- It never writes, moves or deletes anything in the archive (RULES.md rule 4).
- It stores no IV and no Greeks, except the market table's ATM IV above. They are computed when asked for, with the admin's risk-free rate in force that day (the engine's ENG-8). The header's `risk_free_rate` is decoded and kept as `tickvault_rate` in the registry's day record ([security-id-plan](security-id-plan.md) §3), and is never used.
- It does not store bars. OHLC candles are the broker's, downloaded by tickvault and read by the `candles` module (BAR-2, [candles-plan](candles-plan.md)); the derived bars a per-second strategy may use (BAR-3) are computed on the fly from the stored seconds and never stored. Only if computing them proves slow does a derived-bar cache join this plan.

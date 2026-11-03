# The replay store: a plan

**Status: proposed 2026-10-28; its columnar form and admin-set budget decided 2026-10-29 (CACHE-2/CACHE-3, with REP-2, BAR-2/BAR-3, SID-2 and SRC-6). PRJ-6 keeps builds after the close; ENG-8 uses the admin's rate, never tickvault's. The archive timestamp rule, frame times and whole-day `axis_untrusted` flag are retained; SRC-7 confirmed that A1 behavior on 2026-11-03 with no axis rebuild. `registry_check` is independent of the store budget. B4 DATA built the archive-backed chain/matrix day forms and guarded views; §3 now names those interfaces under the aggregate memory budget. The store itself is still unbuilt B2 work. FEED-3/FEED-4 permit archived sources only, no live path.** The plan answers CACHE-1 to CACHE-3 and REP-1 ([decisions.md](../decisions.md)); every number below is measured in the [survey](../reports/2026-10-28/archive-survey.md) or a target still to measure.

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
  v1/                                   format version (rule 9: the release before must read it)
    manifest.json                       per day: sources, their size and mtime, built_at, last_replayed_at, bytes
    2026-10-28/
      index/NIFTY/                      one folder per source file (segments merged)
        grid.bin                        the source's captured seconds (u32 seconds since 00:00 IST), and its gaps
        ts_ms.col                       each captured second's own frame time, `timestamp_unix_ms` (u64)
        securities.bin                  the security ids present that day, each with its presence bitmap
        ltp.col  bid.col  ask.col …     one file per field: blocks of B seconds × the securities present,
                                        each block compressed (LZ4 or zstd level 1), an offset table at the end
      stocks/  index_fno/
  .building/                            a day under construction; renamed into place when complete
```

- **Read by mmap**, block by block. In the security-major candidate a security's values are contiguous, so one security's field for a block is one slice; the second-major candidate instead makes the chain at one second contiguous. Both access patterns in §5 must be measured before choosing an orientation.
- **Read into the run's own day form.** B2's reader will fill the clock's chain `DayColumns` and matrix `MatrixDay`, shared as `SourceDays` when several sources are selected ([simulator](../../engine/next/simulator.md) §2), from the blocks of the fields a run reads. The same aggregate budget and guarded view apply whether the day comes from the store or the archive ([architecture](../../plans/next/architecture.md) §6). B4 DATA built those archive-backed interfaces; no store reader is built yet. The transcoder will stream a day field by field, within the 96 MiB of `ssp-app`'s one system job, never holding a day's raw bytes.
- **A chain at one second** (the dashboard's option-chain view) reads one value per security from the blocks that hold that second. The decoded block stays in memory while the cursor is inside it.
- **Absent is absent.** A strike outside the day's window at some second has its bit clear in the presence bitmap. A price tickvault wrote as `0` is stored as absent too ([tickvault-archive](../reference/tickvault-archive.md)): never a zero (RULES.md rule 5). A second tickvault did not capture is a gap in its source's `grid.bin`.
- **One second, one frame, by `ssp-core::archive`'s rule:** segments merged, frames stably sorted by `timestamp_unix_ms`, the last frame of each second kept and the others counted ([tickvault-archive](../reference/tickvault-archive.md), "Order, duplicates and torn records"). The planned store and the archive path apply the same rule. There is no live path (FEED-3, FEED-4).
- **The frame's own time is kept** in `ts_ms.col`, per source and per captured second, because time to expiry is measured from it, not from the floored second (the engine's ENG-9).
- **Schema-1 index days** (row 28) are transcoded like any other, with `axis_untrusted` in the manifest and their refused frames (vector lengths that differ from the header axis) left as gaps and counted. The store hands them to a reader only when the request names untrusted days explicitly, and the flag travels with them.
- **Prices stay integer paise**, as the archive has them. Rupees exist only at the edge: the API, the dashboard, a strategy's report.
- **Built atomically.** A day is written under `.building/` and renamed into `v1/` once every file is complete and its counts match the source scan. A crash leaves no half-day for the reader.
- **Rebuilt when the source changes.** The manifest records each source file's size and mtime, and a mismatch drops the day. The archive is never touched.

### Experimental block/codec primitives (B2 task 1)

These primitives encode one field's rectangular block, not a day or a published `v1` store. No production block length, codec, orientation or full-store format is chosen here. Experimental bytes have their own magic; no application store path consumes or publishes them. Persisted full-store choices remain `-unverified` until measured and tested for previous-release readability (rule 9), not excused by rebuilding on rollback.

- **Explicit parameters:** capacity exactly 1,024 or 3,600 seconds, actual seconds 1 through capacity (including a short final block), positive security count, security-major or second-major orientation, and LZ4 raw block or zstd level 1 without a dictionary. Input cells are in logical security-major order; the orientation changes physical cell order only. Security ids, source grids, frame timestamps, frame axes and security-presence records remain the later transcode/reader tasks, never inferred from cell positions.
- **Raw bytes:** `N = securities × seconds`; first `ceil(N/8)` validity bytes, least-significant bit first in physical cell order, then `N` little-endian 8-byte values. Price cells are signed `i64` paise, zero becomes unknown; quantity cells are unsigned `u64`, including known zero and the full `u64` range. Unknown cells have a clear bit and an all-zero word. Unused mask bits are zero. Presence and field validity are distinct; no filled gaps, clipping, floats, Greeks or derived bars.
- **Envelope:** exactly 44 header bytes followed by one compressed raw block. Offsets: 0–7 `SSPXBLK\0`; 8–9 experimental version `u16 = 1`; 10 codec `u8` (1 LZ4, 2 zstd level 1); 11 orientation `u8` (1 security-major, 2 second-major); 12 kind `u8` (1 price, 2 quantity); 13–15 reserved zero; 16 capacity `u32`; 20 seconds `u32`; 24 securities `u32`; 28 raw length `u32`; 32 compressed length `u32`; 36 raw CRC-32C `u32`; 40 CRC-32C of bytes 0–39 `u32`. Every multibyte integer is little-endian. No native struct layout or codec size prefix is used.
- **Refusal and bounds:** checked dimensions, exact mask/value/raw/envelope lengths, known version/tags, reserved/padding/unknown-word canonicality, checksums and exactly one codec block/frame. A caller supplies an explicit byte limit, never above the system job's 96 MiB design share; validate lengths before allocation, and account for raw plus maximum compressed output when encoding, input plus raw when decoding. Codec context and producer holdings are additional: the later streaming consumer must reserve their measured working set within the same 96 MiB. This is a bounded-buffer primitive, not a transcode RSS proof or a cache-budget default.
- **Fixtures:** freeze hand-specified raw layouts and reference-codec envelopes independently of the implementation, with exact integer/unknown/zero expectations, both orientations, offsets, truncated/corrupt/noncanonical/oversized refusals and deterministic same-parameter output. Original archive fixtures are not rewritten. Compression choices remain experiments; a byte-identical full-store/transcode benchmark is not claimed by these tests.

### Source grid and security presence (B2 task 3)

- **Metadata only:** build a source-day grid from the archive's already merged `DayAxes` or `MatrixDayScan` and the existing B3 registry, without reading value cells, retaining raw day bytes, registering ids or publishing a store. This is not yet the persisted `grid.bin`/`securities.bin` byte contract; those files must be fixed here before their writer is built.
- **Captured entries:** strictly increasing `u32` seconds since 00:00 IST, each paired with its original `u64 timestamp_unix_ms` and its own axis reference. The bounds are the first and last captured seconds, or absent for an empty source. A missing second has no entry, timestamp or axis. Duplicate/refused counts and the whole-day `axis_untrusted` flag come from the archive scan unchanged.
- **Own identities:** each chain axis retains its actual ascending `i64` strikes, header expiry and spot/VIX/CE/PE ids in archive field order. Each matrix axis retains its own segment's row order, symbols and spot/future ids with their actual expiries and slots; a nonexistent future slot contributes no id. Source names use B3's archive qualifiers, so a chain spot and `INDICES_FnO` spot stay separate even with the same SID. Missing registration or identity is refused, never assigned or substituted.
- **Presence:** strictly ascending `u32` SIDs, each with `ceil(span_seconds/8)` bytes over the inclusive source bounds, LSB first, zero padding. A bit means the instrument is structurally listed in that captured frame, independent of field validity: a zero price does not clear presence, and a captured zero quantity stays known. Gaps and absent rows/strikes/slots have clear bits. The contributed SID set must equal the registry's source-day set.
- **Bounded assembly:** callers supply a metadata byte limit, no greater than the existing 96 MiB primitive ceiling. Check conservative grid/axis/id/bitmap allocation bounds before building; borrowed scans, registry and codec working sets remain additional producer holdings, not an RSS proof. A grid may clear absent cells in an explicitly configured existing experimental `Block` in place, preserving its orientation and integer words; the block's logical security indices use the grid's sorted SID list, never another frame's positions. It supplies no codec, capacity, orientation or cache-budget default.
- **Tests first:** compare every timestamp, source axis and presence bit with the frozen independent tickvault-writer manifests and golden B3 registry. Cover sliding axes, segment row/expiry changes, displaced/refused frames, source distinction, zero-valued listed instruments, empty/refused sources, missing ids, limits and both block orientations. Original fixture bytes remain untouched.

### Never waiting for a transcode

- **An uncached day replays straight from the archive**, decoded as a stream (0.3 s for an index day, 2.5 s for STOCKS, on one core). Its transcode is queued, runs alongside on a capped worker (after the close, if the session is open), and is used from the next replay on.
- **Builds run after the close** (the platform's PRJ-6). `transcode` and `registry_check` are jobs like any other, and no job runs during the F&O session in force on a trading day. Both follow the close, not a clock time: they are queued at `ssp-app`'s start and, after each close, once that day's archive file exists. A day replayed without a strategy during the session (viewing, not backtesting) is read straight from the archive, and its transcode waits in the queue until the close. A build still running at the open is stopped and queued again; a half-built day under `.building/` is discarded, never used.
- **An unarchived day does not exist for StrategySpace.** Neither the store nor the market data API reads an ongoing capture (FEED-3, FEED-4). Once tickvault has saved and compressed the day in the archive, it can be served and later transcoded like any other archived day.
- **A multi-day replay prefetches.** While day *d* replays, day *d + 1* is decoded (or transcoded) on another core, so crossing midnight costs nothing visible (REP-1).
- **The budget** (CACHE-3) is the admin's setting (`cache_budget_gib`, seeded from `SSP_CACHE_BUDGET_GIB`, changed on the admin's storage page). The operator accepts up to about 1.5 TB of `/srv/backup`; the disk's read speed, not its size, is the limit. It is enforced per whole day, least recently replayed first, and lowering it evicts at once. A day in use is never evicted. With no budget set, the store is unconfigured and every day replays straight from the archive.

### Registering a day: `registry_check`

**`registry_check` is the day-registration job.** For each archived day not yet registered, in archive order ([security-id-plan](security-id-plan.md) §3), it appends the day's new keys and its day records to the registry and writes the day's row of the per-day market table. It reads the archive directly and **does not depend on the store or its budget**, so every archived day is registered and has its market row even when the store is unconfigured. Runs are claimed only once the registry holds every archived day they cover.

### The per-day market table

`registry_check` writes one row per underlying and day to `/app/data/market/daily/<UNDERLYING>.parquet`, in the app's data volume rather than the evictable store. Its columns:

| column | type | meaning |
| --- | --- | --- |
| `date` | date | the trading date (IST) |
| `spot_open`, `spot_close` | i64 paise | the spot (its canonical source, [security-id-plan](security-id-plan.md) §3) at the first and last captured seconds inside the F&O session in force |
| `vix_open`, `vix_close` | i64 ×100 | India VIX at the first captured second at or after the session open, and at the last inside the session |
| `realised_var_1s` | f64 | the variance of the spot's 1-second log returns between consecutive captured seconds inside the session, unannualised; a return across a gap is not taken |
| `atm_iv_open`, `atm_iv_close` | f64 | the mean of the ATM call's and put's IV at the first and last captured seconds inside the session; null when either IV is unknown |

The Python analytics read this table (regimes, volatility clustering, IV against realised volatility). They never read the archive or the store ([analytics-worker](../../engine/next/analytics-worker.md), the engine's PY-2). A value not captured is null, never `0` (rule 5). The ATM IV uses the admin's risk-free rate in force that day (ENG-8) and time to expiry from the frame's own `timestamp_unix_ms` (ENG-9); it is null on a day with no rate in force, and rewritten for the days a changed rate covers. On an `axis_untrusted` day (row 28) the row keeps the spot and VIX, which do not depend on the strike axis, and its ATM IVs are null.

## 4. Targets, to be measured in phase 2

Proposals, labelled `-unverified` until measured on `beonedge` with the command recorded (rule 19):

| Operation | Target |
| --- | --- |
| seek to any second of a stored day | under 50 ms |
| replay a stored index day, all ~23,100 s, a no-op strategy, 20 securities | under 0.5 s |
| `registry_check` of one archived day, every source, with its market row | under 10 s on one capped core |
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

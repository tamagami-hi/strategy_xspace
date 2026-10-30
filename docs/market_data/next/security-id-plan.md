# Security ids of our own: a plan

**Status: proposed 2026-10-28 by the planning agent; the scheme decided by the operator 2026-10-29 (SID-2: dense `u32` ids from a durable registry), with rows 15 and 17 answered the same day (the engine's SIM-4, SRC-6), and rows 18, 19 and 25 later that day (BAR-4, FEED-3, the engine's ENG-8). Revised the same day for the readiness reviews: the registry's file format, a reproducible order of first appearance, one canonical source per id, and schema-1 index days marked `axis_untrusted` (row 28). Corrected 2026-10-30, before A2 wrote its first key (rule 20): §2 spells every key out, with literal examples, which the operator confirmed the same day (SID-3, was row 29); §3 gives the bytes of the key's parts and of the first and last day seen, which frames contribute keys, the batches a day is written in, and what the writer does with a torn tail and with a bad record. Built for index chains in A2 (`175569c`–`0a75743`, [build log](../build-log.md) A2); stocks, futures, VIX's attributes and candles wait for B3 and C1. Corrected again on 2026-10-30 for the platform's PRJ-9, before A3: the exchange comes from one classifier (§2), the underlying is its folder's name and the sources' order its bytes, an underlying the classifier has no row for is listed but not registered, and reading a record needs no classifier (§3).** It answers SID-1, SID-2 and SID-3 ([decisions.md](../decisions.md)).

## 1. What the operator asked for

> "map each element like with a security id of our own like how api subscription to brokers like dhan and zerodha does."

A strategy subscribes to securities by id, as it would to Dhan's `security_id` or Kite's `instrument_token`. The replay then delivers only those. The ids are ours, because the archive has no single numbering: index option files carry **no tokens at all**, and the matrix files carry Kite tokens that Kite recycles across expiries.

## 2. The key

Every security has one canonical key, built only from what the archive itself records:

| Kind | Key | Where it comes from |
| --- | --- | --- |
| index spot | `IDX:<exchange>:<underlying>` | canonical: `spot_price` in that underlying's own chain file; also the `spot` leg in `INDICES_FnO` (by name, §3) |
| India VIX | `IDX:NSE:INDIAVIX` | canonical: `vix` in NIFTY's chain file; the same value is in every index chain frame (by name, §3) |
| index option | `OPT:<exchange>:<underlying>:<expiry>:<strike paise>:<CE\|PE>` | the header's underlying and expiry, the frame's own strike, the side |
| index future | `FUT:<exchange>:<underlying>:<expiry>` | `INDICES_FnO` header, `futures[i].expiry` |
| stock | `EQ:NSE:<tradingsymbol>` | `STOCKS` header, `tradingsymbol` verbatim (`M&M`, `BAJAJ-AUTO`) |
| stock future | `FUT:NFO:<tradingsymbol>:<expiry>` | `STOCKS` header, `futures[i].expiry` |

**How a key is spelled** (fixed on 2026-10-30, before the first key was written, and confirmed by the operator the same day, SID-3; keys are permanent once deployed):

- **Fields** are joined by `:`, and no field holds one. Keys compare byte for byte.
- **The kind** is `IDX` (an index spot or India VIX), `OPT`, `FUT` or `EQ`.
- **The exchange** is where the instrument itself trades. An index spot, India VIX and a stock take the exchange: `NSE`, or `BSE` for SENSEX and BANKEX. An option or a future takes the exchange's derivatives segment: `NFO`, or `BFO` for SENSEX and BANKEX. These are the codes Kite uses; a broker token is never part of a key, since tokens are recycled and the option files have none. **The exchange comes from the exchange classifier** (`ssp-core::exchange`, [architecture](../../plans/next/architecture.md) §2), the one place it is kept (the platform's PRJ-9): a row per index (BANKEX and SENSEX on BSE, BANKNIFTY, FINNIFTY, MIDCPNIFTY, NIFTY and INDIAVIX on NSE) and one rule for stocks, every F&O stock on NSE. Spelling a key is one of the four places that read it.
- **The underlying** is the chain file header's `underlying`, verbatim, which A1 checks equals its folder under `INDICES/`: today `BANKEX`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `NIFTY` or `SENSEX`, and any index tickvault starts saving is its folder's name (§3). India VIX is `INDIAVIX`. A stock's tradingsymbol is the `STOCKS` header's, verbatim (`M&M`, `BAJAJ-AUTO`).
- **The expiry** is the header's `expiry_date` as written, `YYYY-MM-DD`.
- **The strike** is the frame's own axis value (schema 2) or its header's (schema 1), in paise, written as a decimal integer with no sign, separator or leading zero; A1 refuses an axis whose strikes are not positive.
- **The side** is `CE` or `PE`.

| security | key |
| --- | --- |
| NIFTY's spot | `IDX:NSE:NIFTY` |
| India VIX | `IDX:NSE:INDIAVIX` |
| a NIFTY option: the 24,200 call expiring 2026-11-03 | `OPT:NFO:NIFTY:2026-11-03:2420000:CE` |
| a SENSEX option: the 82,000 put expiring 2026-10-29 | `OPT:BFO:SENSEX:2026-10-29:8200000:PE` |

SENSEX's own spot is `IDX:BSE:SENSEX`. The NIFTY option is in the test archive (NIFTY 2026-10-29), so the golden registry (`tests/fixtures/registry/registry.v1.log`) holds it.

## 3. The id

- **A dense `u32`, assigned the first time a key is seen and never reused or reassigned.** Dense, so a replay can index arrays by it. Never reused, so a saved strategy, a result or a chart that names an id means the same instrument for ever.
- **Assigned in the order of first appearance,** defined completely so the same archive always yields the same ids:
  1. **days** in the order they are registered, which is date order for the archive as it stands;
  2. **within a day, sources** in a fixed order: the index chain files by underlying name, compared byte by byte (today `BANKEX`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `NIFTY`, `SENSEX`; a new index takes its name's place, as `NIFTYNXT50` would between `NIFTY` and `SENSEX`), then `INDICES_FnO`, then `STOCKS`;
  3. **within a file,** frames in `ssp-core::archive`'s order (segments merged and stably sorted by `timestamp_unix_ms`, [tickvault-archive](../reference/tickvault-archive.md));
  4. **within a frame,** a fixed field order: for an index chain, its index's spot, then India VIX, then the strikes of the frame's own axis ascending, the CE before the PE at each strike; for a matrix file, its rows in header order, each row's spot and then its futures (current, mid, far).
- **Which frames contribute** (checked on 2026-10-30 against items 3 and 4, before A2): every frame the day keeps after the merge contributes every key of item 4, whatever its values. A price of 0 is unknown (rule 5) but still names its instrument, so a frame with an unknown spot contributes the spot's key. A refused frame contributes none: it is not a frame (A1). A frame the merge displaced within its second, a duplicate, contributes none, since the one-second grid never replays it. A schema-1 frame's axis is its header's (below). India VIX's key comes from every index chain frame, so its id is assigned at the first frame registered, whatever the source; its canonical source for values stays NIFTY's chain file (below). A key's id is assigned at its first contribution and never moves.
- **A source-day refused whole** (a file refused, or segments that disagree, A1) is not registered: it adds no key and gets no day record. Registration reports it and goes on with the next source-day, so a later release that reads it registers it then, after the existing ids, as an older day added later.
- **An underlying the classifier has no row for** (an index whose folder tickvault starts writing before a release classifies it) is listed, not registered. The archive's listing names every folder under `INDICES/` whose name is capital letters and digits, 1 to 31 bytes (a folder named otherwise stays ignored as `unknown_underlying`), and registration skips the unclassified underlying's source-days and reports them as `unclassified`: they add no key and get no day record, since a key cannot be spelled without its exchange (§2), and nothing guesses one (rule 5). The catalogue lists the underlying with its days and the reason `unclassified` ([http-api](../../plans/next/http-api.md) §8). Once a release adds its row (after the operator confirms its exchange, [architecture](../../plans/next/architecture.md) §2), the next registration registers its days in archive order after the existing ids, as an older day added later (below), and no id moves.
- **Reading needs no classifier.** A key record holds its exchange among its parts (kind 1, below), so a reader spells each key from the record alone. For an underlying the classifier has a row for, a record whose exchange differs from that row is a bad record: a row never changes once its underlying's first key is registered (SID-2, rule 9), and the golden registries' tests fail if it does. A record naming an underlying the reader's release has no row for is read as recorded and served by id and by key, so a release still reads the keys a later release classified and registered (rule 9). It registers no new key for that underlying, whose next days wait as `unclassified`.
- **The registry is durable, not cache.** It lives in the app's data volume (`/app/data/registry/`), not under the evictable replay store, and it is append-only. Only `ssp-app` writes it, through its `registry_check` job ([replay-store-plan](replay-store-plan.md) §3, "Registering a day"); in A2 that is the function `register_index_chains` in `ssp-core::registry`, which `ssp-app check register` calls ([architecture](../../plans/next/architecture.md) §2), and A6 queues it as the job; `ssp-feed` mounts it read-only at `/app/data/registry`.
- **An older day added later appends after the existing ids** (tickvault's `INDICES_HIS`, or a late file): its new keys get the next ids and no id moves. So the rebuild check does not renumber from scratch: it **replays the registry's own log**, re-deriving each registered day's keys from the archive in the log's day order, and checks that every key maps to the id the log holds and every id to its key. A rebuild is a recovery path checked against the log, never a silent replacement.
- **Attributes beside each id:** the kind, the key's parts, the first and last day seen (taken from the day records' `ids`, below), the lot size where the archive records it (stocks and futures only), and the Kite tokens seen with the day each held, from the archive's matrix headers and from candle files' headers ([candles-plan](candles-plan.md) §3). They are lookups, never identity.
- **A day record per source file,** beside the ids: the trading date, the source and its segments with each segment's `schema_version`, valid frames and `tickvault_rate`, the chain's `expiry_date` (index chains), the frame count, the duplicate and refused frame counts, `axis_untrusted` (true when an index chain day has a schema-1 segment, row 28), and the ids its kept frames contribute. `tickvault_rate` is each segment header's `risk_free_rate`, decoded so that every field is wired (rule 15) and kept for comparison. It is never used: IV and Greeks use the admin's `risk_free_rates` table, the RBI repo rate (the engine's ENG-8).
- **One id, one canonical source.** An id fed by several files is read, by the builder and by the market data API, from its canonical source alone (§2): an index spot from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the reader names it explicitly (a source qualifier: the `INDICES_FnO` spot leg, or another index's chain for VIX), and the answer says which source it came from. On a day without the canonical file, the value is unknown unless a source is named.
- **Schema-1 index days** (row 28) are registered like any other, since their header axes name listed strikes, but their day records carry `axis_untrusted`, and runs leave such days out unless they are named explicitly.
- **Today's new keys wait for the close.** The registry is written by `ssp-app`'s `registry_check` job, which runs only after the F&O session (the platform's PRJ-6), once tickvault has archived the day. Today's new keys are then appended in archive order, like any day's. Until then, the market data API serves a key first seen today by its canonical key alone ([feed-api-plan](feed-api-plan.md) §5); assigning ids live would break the archive-order rebuild check.
- **Lot sizes for trading come from the admin's date-effective table** (the engine's SIM-4), for every kind, index options included; the archive's own lot sizes are kept as attributes and shown beside the table's value when they differ. No broker id (Dhan's or Kite's) is needed for a backtest.

### The registry's file

`/app/data/registry/registry.v1.log`, one file, append-only, **a stored format under RULES.md rule 9** (the release before must read it, or the release ships a migration that writes `registry.v2.log` beside it and keeps the old file). Its bytes were fixed on 2026-10-30, before A2 wrote the first key; `tests/fixtures/registry/registry.v1.log` is a golden copy built from the test archive, which every later release must still read.

```
header   := "SSPREG" (6 bytes)  u16 format_version = 1  u64 created_unix_ms
record   := u32 payload_len (LE)  u8 kind  payload[payload_len - 1]  u32 crc32c(kind ‖ payload)
log      := header batch*
batch    := (key | attribute)* day       one source of one day: the keys it adds, then its day record
kind 1   key        u32 id, String key, String exchange, String symbol, String expiry, i64 strike_paise,
                    u8 side, u8 kind of security
kind 2   day        String date, String source,
                    Vec<segment {String name, u32 schema_version, u64 frames, f64 tickvault_rate}>,
                    String expiry_date (or ""), u64 frames, u64 duplicates, u64 refused, u8 axis_untrusted,
                    Vec<u32> ids
kind 3   attribute  u32 id, String name, String value, String first_date, String last_date
                    (Kite tokens with their days, lot sizes the archive records; written from B3)
```

Integers little-endian; a `String` a `u64` length and UTF-8, a `Vec` a `u64` count and its elements, as tickvault's files. `payload_len` counts the kind byte and the payload and lies between 1 and 1,048,576; the CRC is CRC-32C (Castagnoli), stored little-endian.

- **The key's parts** (kind 1) are its fields of §2, so a lookup never parses a key: `exchange` (`NSE`, `BSE`, `NFO` or `BFO`), `symbol` (the underlying, `INDIAVIX`, or a tradingsymbol), `expiry` (`YYYY-MM-DD` for an option or a future, else empty), `strike_paise` (above 0 for an option, else 0), `side` (1 for CE and 2 for PE on an option, else 0), and the kind of security: 1 an index spot, 2 India VIX, 3 an index option, 4 an index future, 5 a stock, 6 a stock future. A reader spells the key again from its parts and refuses a record whose spelling differs, whose parts do not fit its kind, or whose exchange is not the one the classifier's row gives its underlying (when the release has a row for it, above), so the two never disagree.
- **The day record** (kind 2): `date` is `YYYY-MM-DD`; `source` is the archive folder (`INDICES/NIFTY`; `INDICES_FnO` and `STOCKS` from B3); each segment names its file (`2026-08-31.p2.bin.zst`), its header's `schema_version`, the valid frames it holds and its header's `risk_free_rate` as `tickvault_rate`; `frames` are the frames kept after the merge, `duplicates` the valid frames the merge displaced, `refused` every refused frame; `axis_untrusted` is 1 or 0; `ids` lists, strictly ascending, every id the kept frames contribute that day, new or old.
- **The rate is kept per segment,** because each segment is a file with its own header and A1 checks only that segments agree on the date, the underlying and the expiry; keeping one segment's rate would drop the other's (rule 5). On `beonedge` on 2026-10-30, the only two-segment days, NIFTY's and FINNIFTY's 2026-08-31, have equal rates. Nothing computes with it (ENG-8).
- **First and last day seen are not written per key.** A reader takes them from the day records: an id's first day seen is the earliest `date` whose `ids` hold it, and its last day seen the latest. A key seen every day costs 4 bytes a day in one list, never a record a day.
- **A later release may add a field** at the end of a record's payload (rule 9): a reader ignores the bytes after the fields it knows. A kind other than 1, 2 or 3 is refused; a new kind is a new file, `registry.v2.log`.
- **Appends are atomic.** One writer at a time: `ssp-app`, holding an exclusive lock on `registry.lock` beside the file (std's `File::try_lock`, an `flock`; a writer that finds it held stops, naming the lock). The folder must exist; the writer creates the file with its header and fsyncs the file and the folder. A day's batches, its sources in order, are encoded into one buffer, written with a single `write` at the end of the file and fsynced before the day counts as registered.
- **Readers follow the file's length** (`ssp-app`'s other threads, `ssp-feed`). They read complete records only, check each CRC, and serve a batch once its day record is complete, picking up appends as the file grows. A record the file ends inside of is not yet written, and a reader waits for it.
- **A torn tail** is a record the file ends inside of: fewer than its 4 length bytes, or a length in its range and fewer than the 8 + `payload_len` bytes it declares. On start, the writer truncates the file to the end of the last day record (or of the header), so the torn record goes with the complete records of its unfinished batch, which no fsync confirmed, and fsyncs. It never truncates anything else. A file shorter than its 16-byte header holds no record, and the writer writes the header again.
- **A bad record that is not a torn tail** stops the reader and the writer wherever it is, the last record included: a record whose length is outside its range, as soon as its 4 length bytes are there (a length that cannot be right cannot say where the record ends), or a complete record whose CRC fails, whose kind is unknown, whose payload does not parse, or which breaks the order below. A reader stops at it and never skips past. **The writer refuses to open the registry:** it truncates nothing and appends nothing, and registration fails, naming the record's offset. Repairing the file is the operator's decision; no rebuild replaces it.
- **The order is checked.** Key ids run 1, 2, 3 … in file order, each key appears once, an attribute names an id already assigned, and a day record names a (date, source) not registered before and lists only ids already assigned, among them every id its own batch added. A gap, a repeat or any other break is refused as a bad record.

## 4. Subscribing

A strategy names what it wants by id or by a query resolved each second against what that second holds:

- `NIFTY spot`, `NIFTY options, nearest expiry, ATM ± 5, both sides`, `the 30 most liquid F&O stocks' current futures`;
- the replay resolves a query to ids at each second, from the frame's own axis (RULES.md rule 5), and delivers the fields asked for;
- a query that resolves to a different set than the second before reports the change. A strategy is never handed a silently shifted strike.

## 5. Answered

- **Row 13 → SID-2 (2026-10-29):** dense registry ids, as §3 describes, not a hash of the key.
- **Row 15 → the engine's SIM-4 (2026-10-29):** lot sizes come from the admin's date-effective table (§3); no Dhan or Kite id is needed, so no instrument master is read.
- **Row 17 → SRC-6 (2026-10-29):** an index's spot is one security fed by two named sources. Its canonical source is its own chain file's `spot_price`, from the same frame as the options the builder trades; the `INDICES_FnO` spot leg (with its own OHLC and depth, from 2026-08-10) is read only by name, with a source qualifier (§3), by the market data API and the dashboard's charts. Neither is chosen silently.
- **Row 18 → BAR-4 (2026-10-29):** candle files carry the identity header of [candles-plan](candles-plan.md) §3, one file per instrument and trading day.
- **Row 25 → the engine's ENG-8 (2026-10-29):** the header's risk-free rate is kept as `tickvault_rate` and never used (§3).
- **Row 29 → SID-3 (2026-10-30):** §2's literal keys are right, and every key is spelled as they are, as A2 built them.

## 6. Candles map to the same keys

Broker candle files (BAR-2, [candles-plan](candles-plan.md)) carry an instrument's identity in their header, and the `candles` module builds the same canonical key from it (§2). **An option in a candle file and the same option in a chain file are one security with one id**; a key first seen in a candle file is appended to the registry like any other: candle files are registered per trading day, in date order, after that day's archive sources, ordered by timeframe, segment and path. Candles that arrive for days already registered append after the existing ids, and the rebuild check replays the log's order (§3). The files are stored date-wise, one per day, with that header (BAR-4), and the reader is built once tickvault has written them.

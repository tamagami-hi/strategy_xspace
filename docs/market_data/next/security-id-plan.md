# Security ids of our own: a plan

**Status: proposed 2026-10-28 by the planning agent; the scheme decided by the operator 2026-10-29 (SID-2: dense `u32` ids from a durable registry), with rows 15 and 17 answered the same day (the engine's SIM-4, SRC-6), and rows 18, 19 and 25 later that day (BAR-4, FEED-3, the engine's ENG-8). Revised the same day for the readiness reviews: the registry's file format, a reproducible order of first appearance, one canonical source per id, and schema-1 index days marked `axis_untrusted` (row 28). Nothing is built.** It answers SID-1 and SID-2 ([decisions.md](../decisions.md)).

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

The exchange is NSE/NFO, except SENSEX and BANKEX, which are BSE/BFO. The key never uses a broker token: tokens are recycled, and the option files have none.

## 3. The id

- **A dense `u32`, assigned the first time a key is seen and never reused or reassigned.** Dense, so a replay can index arrays by it. Never reused, so a saved strategy, a result or a chart that names an id means the same instrument for ever.
- **Assigned in the order of first appearance,** defined completely so the same archive always yields the same ids:
  1. **days** in the order they are registered, which is date order for the archive as it stands;
  2. **within a day, sources** in a fixed order: the index chain files by underlying name (`BANKEX`, `BANKNIFTY`, `FINNIFTY`, `MIDCPNIFTY`, `NIFTY`, `SENSEX`), then `INDICES_FnO`, then `STOCKS`;
  3. **within a file,** frames in `ssp-core::archive`'s order (segments merged and stably sorted by `timestamp_unix_ms`, [tickvault-archive](../reference/tickvault-archive.md));
  4. **within a frame,** a fixed field order: for an index chain, the spot, then VIX, then the strikes ascending, the CE before the PE at each strike; for a matrix file, its rows in header order, each row's spot and then its futures (current, mid, far).
- **The registry is durable, not cache.** It lives in the app's data volume (`/app/data/registry/`), not under the evictable replay store, and it is append-only. Only `ssp-app` writes it, through its `registry_check` job ([replay-store-plan](replay-store-plan.md) §3, "Registering a day"); `ssp-feed` mounts it read-only at `/app/data/registry`.
- **An older day added later appends after the existing ids** (tickvault's `INDICES_HIS`, or a late file): its new keys get the next ids and no id moves. So the rebuild check does not renumber from scratch: it **replays the registry's own log**, re-deriving each registered day's keys from the archive in the log's day order, and checks that every key maps to the id the log holds and every id to its key. A rebuild is a recovery path checked against the log, never a silent replacement.
- **Attributes beside each id:** the kind, the key's parts, the first and last day seen, the lot size where the archive records it (stocks and futures only), and the Kite tokens seen with the day each held, from the archive's matrix headers and from candle files' headers ([candles-plan](candles-plan.md) §3). They are lookups, never identity.
- **A day record per source file,** beside the ids: the trading date, the source and its segments with each segment's `schema_version`, the chain's `expiry_date` (index chains), the frame count, the duplicate and refused frame counts, `axis_untrusted` (true when an index chain day has a schema-1 segment, row 28), and `tickvault_rate`. That last field is the header's `risk_free_rate`, decoded so that every field is wired (rule 15) and kept for comparison. It is never used: IV and Greeks use the admin's `risk_free_rates` table, the RBI repo rate (the engine's ENG-8).
- **One id, one canonical source.** An id fed by several files is read, by the builder and by the market data API, from its canonical source alone (§2): an index spot from its own chain file's `spot_price`, India VIX from NIFTY's chain file. Another source is read only when the reader names it explicitly (a source qualifier: the `INDICES_FnO` spot leg, or another index's chain for VIX), and the answer says which source it came from. On a day without the canonical file, the value is unknown unless a source is named.
- **Schema-1 index days** (row 28) are registered like any other, since their header axes name listed strikes, but their day records carry `axis_untrusted`, and runs leave such days out unless they are named explicitly.
- **Today's new keys wait for the close.** The registry is written by `ssp-app`'s `registry_check` job, which runs only after the F&O session (the platform's PRJ-6), once tickvault has archived the day. Today's new keys are then appended in archive order, like any day's. Until then, the market data API serves a key first seen today by its canonical key alone ([feed-api-plan](feed-api-plan.md) §5); assigning ids live would break the archive-order rebuild check.
- **Lot sizes for trading come from the admin's date-effective table** (the engine's SIM-4), for every kind, index options included; the archive's own lot sizes are kept as attributes and shown beside the table's value when they differ. No broker id (Dhan's or Kite's) is needed for a backtest.

### The registry's file

`/app/data/registry/registry.v1.log`, one file, append-only, **a stored format under RULES.md rule 9** (the release before must read it, or the release ships a migration that writes `registry.v2.log` beside it and keeps the old file):

```
header   := "SSPREG" (6 bytes)  u16 format_version = 1  u64 created_unix_ms
record   := u32 payload_len (LE)  u8 kind  payload[payload_len - 1]  u32 crc32c(kind ‖ payload)
kind 1   key        u32 id, String key, the key's parts, u8 kind of security
kind 2   day        String date, String source, Vec<segment {String name, u32 schema_version, u64 frames}>,
                    String expiry_date (or ""), u64 frames, u64 duplicates, u64 refused,
                    u8 axis_untrusted, f64 tickvault_rate
kind 3   attribute  u32 id, String name, String value, String first_date, String last_date
                    (Kite tokens with their days, lot sizes the archive records, first and last day seen)
```

Integers little-endian, a `String` a `u64` length and UTF-8, as tickvault's files.

- **Appends are atomic.** One writer at a time (`ssp-app`, holding an exclusive `flock` on `registry.lock` beside the file): a day's records are encoded into one buffer, written with a single `write` at the end of the file, and `fsync`ed before the job reports the day registered. On start, the writer verifies the records and truncates a torn last record left by a crash.
- **Readers follow the file's length.** A reader (`ssp-app`'s other threads, `ssp-feed`) reads complete records only, checks each CRC, and picks up appends by watching the file's size; a record whose CRC fails is refused and the reader stops at it, never skipping past.
- **Ids are the order of `key` records**, starting at 1 and dense; a gap or a repeat in the log is refused.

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

## 6. Candles map to the same keys

Broker candle files (BAR-2, [candles-plan](candles-plan.md)) carry an instrument's identity in their header, and the `candles` module builds the same canonical key from it (§2). **An option in a candle file and the same option in a chain file are one security with one id**; a key first seen in a candle file is appended to the registry like any other: candle files are registered per trading day, in date order, after that day's archive sources, ordered by timeframe, segment and path. Candles that arrive for days already registered append after the existing ids, and the rebuild check replays the log's order (§3). The files are stored date-wise, one per day, with that header (BAR-4), and the reader is built once tickvault has written them.

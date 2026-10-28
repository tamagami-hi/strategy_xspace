# Security ids of our own: a plan

**Status: proposed 2026-10-28 by the planning agent; the scheme decided by the operator 2026-10-29 (SID-2: dense `u32` ids from a durable registry), with rows 15 and 17 answered the same day (the engine's SIM-4, SRC-6). Nothing is built.** It answers SID-1 and SID-2 ([decisions.md](../decisions.md)).

## 1. What the operator asked for

> "map each element like with a security id of our own like how api subscription to brokers like dhan and zerodha does."

A strategy subscribes to securities by id, as it would to Dhan's `security_id` or Kite's `instrument_token`. The replay then delivers only those. The ids are ours, because the archive has no single numbering: index option files carry **no tokens at all**, and the matrix files carry Kite tokens that Kite recycles across expiries.

## 2. The key

Every security has one canonical key, built only from what the archive itself records:

| Kind | Key | Where it comes from |
| --- | --- | --- |
| index spot | `IDX:<exchange>:<underlying>` | `spot_price` in an index chain file; the `spot` leg in `INDICES_FnO` |
| India VIX | `IDX:NSE:INDIAVIX` | `vix` in every index chain frame |
| index option | `OPT:<exchange>:<underlying>:<expiry>:<strike paise>:<CE\|PE>` | the header's underlying and expiry, the frame's own strike, the side |
| index future | `FUT:<exchange>:<underlying>:<expiry>` | `INDICES_FnO` header, `futures[i].expiry` |
| stock | `EQ:NSE:<tradingsymbol>` | `STOCKS` header, `tradingsymbol` verbatim (`M&M`, `BAJAJ-AUTO`) |
| stock future | `FUT:NFO:<tradingsymbol>:<expiry>` | `STOCKS` header, `futures[i].expiry` |

The exchange is NSE/NFO, except SENSEX and BANKEX, which are BSE/BFO. The key never uses a broker token: tokens are recycled, and the option files have none.

## 3. The id

- **A dense `u32`, assigned the first time a key is seen and never reused or reassigned.** Dense, so a replay can index arrays by it. Never reused, so a saved strategy, a result or a chart that names an id means the same instrument for ever.
- **Assigned in archive order:** day ascending, then source (`INDICES/<underlying>` alphabetically, `INDICES_FnO`, `STOCKS`), then the order of first appearance within the file. The same archive therefore always yields the same ids, and a rebuild can be checked against the saved registry.
- **The registry is durable, not cache.** It lives in the app's data volume (`/app/data/registry/`), not under the evictable replay store, and it is append-only. A rebuild from the archive is a recovery path checked against it, never a silent replacement. If an older day is ever added to the archive (tickvault's `INDICES_HIS`), its new keys get new ids and old ids do not move.
- **Attributes beside each id:** the kind, the key's parts, the first and last day seen, the lot size where the archive records it (stocks and futures only), and the Kite tokens seen with the day each held, from the archive's matrix headers and from candle files' headers ([candles-plan](candles-plan.md) §3). They are lookups, never identity.
- **Lot sizes for trading come from the admin's date-effective table** (the engine's SIM-4), for every kind, index options included; the archive's own lot sizes are kept as attributes and shown beside the table's value when they differ. No broker id (Dhan's or Kite's) is needed for a backtest.

## 4. Subscribing

A strategy names what it wants by id or by a query resolved each second against what that second holds:

- `NIFTY spot`, `NIFTY options, nearest expiry, ATM ± 5, both sides`, `the 30 most liquid F&O stocks' current futures`;
- the replay resolves a query to ids at each second, from the frame's own axis (RULES.md rule 5), and delivers the fields asked for;
- a query that resolves to a different set than the second before reports the change. A strategy is never handed a silently shifted strike.

## 5. Answered

- **Row 13 → SID-2 (2026-10-29):** dense registry ids, as §3 describes, not a hash of the key.
- **Row 15 → the engine's SIM-4 (2026-10-29):** lot sizes come from the admin's date-effective table (§3); no Dhan or Kite id is needed, so no instrument master is read.
- **Row 17 → SRC-6 (2026-10-29):** an index's spot is one security fed by two named sources. The builder uses the chain file's `spot_price`, from the same frame as the options it trades; a Python strategy may ask for the `INDICES_FnO` spot leg (with its own OHLC and depth, from 2026-08-10) by name. Neither is chosen silently.

## 6. Candles map to the same keys

Broker candle files (BAR-2, [candles-plan](candles-plan.md)) carry an instrument's identity in their header, and the `candles` module builds the same canonical key from it (§2). **An option in a candle file and the same option in a chain file are one security with one id**; a key first seen in a candle file is appended to the registry like any other, in the order the registry's rebuild check can reproduce (archive order first, then candle files by timeframe, segment and path). The layout those headers come in is still row 18 ([questions.md](../questions.md)).

# Security ids of our own: a plan

**Status: proposed 2026-10-28 by the planning agent, for the operator's review. SID-1 is decided ([decisions.md](../decisions.md)); the scheme below is not, and nothing is built.** Open: rows 13, 15 and 17 ([questions.md](../questions.md)).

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
- **Attributes beside each id:** the kind, the key's parts, the first and last day seen, the lot size where the archive records it (stocks and futures only), and the Kite tokens seen with the day each held. They are lookups. A Dhan `security_id` joins only through an instrument master (row 15).

## 4. Subscribing

A strategy names what it wants by id or by a query resolved each second against what that second holds:

- `NIFTY spot`, `NIFTY options, nearest expiry, ATM ± 5, both sides`, `the 30 most liquid F&O stocks' current futures`;
- the replay resolves a query to ids at each second, from the frame's own axis (RULES.md rule 5), and delivers the fields asked for;
- a query that resolves to a different set than the second before reports the change. A strategy is never handed a silently shifted strike.

## 5. Open

- **Row 13:** dense registry ids (this plan) against a hash of the key (stable without a registry, but 64-bit and not dense).
- **Row 15:** lot sizes and Dhan ids for index options need an instrument master the archive does not hold.
- **Row 17:** an index's spot comes from two files (the chain's `spot_price`, and the `INDICES_FnO` spot leg with its own OHLC and depth). Under this plan they are one security fed by two sources, and the question is which one a strategy sees.

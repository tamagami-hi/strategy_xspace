# What tickvault writes

**A summary for this project's reader, not the authority.** The authority is tickvault's own specification: `~/PROJECTS/market_data_dwndr/docs/20-data-and-storage/bin-structure-spec.md` (locked) and `backend/app/bin_codec/layout.py` (the code that writes it). Where this page and they differ, they win and this page is corrected (RULES.md, Preparing context 4). Read on 2026-10-28 at `market_data_dwndr` `5f62a2f`; the VPS ran `market-data-dwndr-backend:0.2.1`.

## Where the files are

`/srv/data/DATA_DOWNLOADER/ARCHIVE/` on `beonedge`, owned by uid 10001, files mode 0600:

```
INDICES/<UNDERLYING>/<YYYY-MM-DD>.bin.zst   option chain, one underlying (NIFTY, BANKNIFTY, FINNIFTY,
                                            MIDCPNIFTY, SENSEX, BANKEX), L1, 1 Hz
STOCKS/<YYYY-MM-DD>.bin.zst                 every F&O stock: spot + 3 futures, L5, 1 Hz, as a matrix
INDICES_FnO/<YYYY-MM-DD>.bin.zst            every index: spot + 3 futures, L5, 1 Hz, as a matrix
```

A day may also have **axis segments**, `<date>.p2.bin.zst` and on, in the same folder (below). Dotfiles are interrupted writes and are never read. The raw `.bin` exists only during the session under tickvault's live `MARKET_DATA/`; at the close it is compressed whole with **zstd level 17** into the archive and the raw file is removed once the archive is verified.

## Framing (every file)

```
file  := header_frame  data_frame*
frame := u32 payload_len (LE)   payload[payload_len]
```

The first payload is the header (tag `u32 0`), every later one a data frame (tag `u32 1`), one per captured second. All integers are little-endian. A `String` is a `u64` byte length and UTF-8 bytes; a `Vec<T>` is a `u64` count and the elements. **Prices are `i64` paise** (₹24,567.05 is `2456705`; India VIX 12.34 is `1234`); quantities, open interest, volume, tokens, timestamps and sequences are `u64`; depth order counts are `u32`. The only float is the header's `f64` risk-free rate.

## Index option chain (`INDICES/…`), schema 2

**Header:** `tag`, `schema_version = 2`, `trading_date`, `underlying`, `expiry_date` (one expiry per file), `risk_free_rate`.

**Frame:** `tag`, `timestamp_unix_ms`, `sequence`, `spot_price` (paise), `vix` (×100), then `calls` (15 vectors), `strikes` (`Vec<i64>`, paise, strictly ascending), `puts` (15 vectors). All 31 vectors have the frame's own length *N* (at most 101, ATM ± 50), and **position *i* of every vector is the strike `strikes[i]`**. *N* and the strikes may change from one frame to the next within a file.

**The 15 columns per side, in order:** `ltp` i64, `oi` u64, `volume` u64, `buy_quantity` u64, `sell_quantity` u64, `bid` i64, `bid_qty` u64, `ask` i64, `ask_qty` u64, `oi_day_high` u64, `oi_day_low` u64, `ohlc_open` i64, `ohlc_high` i64, `ohlc_low` i64, `ohlc_close` i64.

**Schema 1** (older files) has no `strikes` in the frame: the strike vector is in the header and applies to every frame. A schema change never shares a file: the first v2 run after the change continued in a new `.pN` segment.

**Not stored:** IV and the Greeks (recomputed from the header's risk-free rate), `change`, `change_in_oi`. **No instrument tokens and no lot sizes** are in an index file: an option is known only as (underlying, expiry, strike, CE or PE).

## Matrix files (`STOCKS/…` schema 1, `INDICES_FnO/…` schema 1)

**Header (stocks):** `tag`, `schema_version`, `trading_date`, `risk_free_rate`, then `Vec<StockRef>`: `tradingsymbol` (verbatim, e.g. `M&M`), `name`, `spot_token` u64, `lot_size` u32, and `Vec<FutureRef>` (1 to 3, ordered current, mid, far): `token` u64, `expiry` String, `lot_size` u32.

**Header (index F&O):** the same shape with `Vec<IndexFnoRef>`: `underlying`, `spot_symbol`, `spot_token`, `futures`.

**Frame:** `tag`, `timestamp_unix_ms`, `sequence`, then four legs, `spot`, `fut_current`, `fut_mid`, `fut_far`, each an `InstrColumns` across all *N* rows in header order:

- eleven scalar vectors: `ltp` i64, `oi` u64 (0 for spot), `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low` (u64), `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` (i64);
- `depth`: exactly 5 levels, best first, each six vectors: `bid_price` i64, `bid_qty` u64, `bid_orders` u32, `ask_price` i64, `ask_qty` u64, `ask_orders` u32.

A row with fewer than three futures has **undefined values** in its unused `fut_*` slots; whether a slot is valid comes from the header's `futures.len()`. A price of `0` means no data.

**Axis segments.** The header fixes the rows. When tickvault's board changes width mid-day it rolls to a new segment (`<date>.p2.bin`) with its own header rather than appending frames of another width; an oscillating board reuses the segment that already matches. **A day is the union of its segments**, ordered by timestamp, each frame decoded against its own segment's header.

## Sizes (2026-10-28, raw)

NIFTY or SENSEX about 585 MB a day (≈ 23,100 frames of about 25.3 KB), INDICES_FnO 191 MB, STOCKS 5.83 GB (about 0.26 MB a frame). Compression is 14–27×. Measured in [the 2026-10-28 survey](../reports/2026-10-28/archive-survey.md).

## What tickvault learned the hard way

- **v1's header-level strike axis mis-labelled whole days**: a restart could change which strikes the ATM ± 50 window covered while keeping the count, so every frame decoded fine against the wrong strikes (8 of 15 NIFTY sessions, about 128,110 frames, measured by tickvault). v2 puts the axis in every frame. This project's reader takes each v2 frame's own axis and never reuses one frame's axis for another (RULES.md, rule 5).
- **Equal counts never imply equal axes.** The same check applies to the matrix files: a frame whose vectors do not match its header's row count is refused, never padded.

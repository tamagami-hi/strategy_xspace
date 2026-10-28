# Broker candles: a plan

**Status: proposed 2026-10-29 by the planning agent. BAR-2 is decided ([decisions.md](../decisions.md)): OHLC candles come from tickvault's upgrade, not from the 1-second grid. The file layout is open (row 18, [questions.md](../questions.md)); §3 is this project's proposal to tickvault, and the reader is built against whatever tickvault actually writes. Nothing is built.** Names follow [architecture.md](../../plans/next/architecture.md): the reader is `ssp-core`'s `candles` module, the files are mounted at `/data/candles` (`SSP_CANDLES_DIR`).

## 1. What tickvault will provide

**The operator, 2026-10-29:** tickvault is being upgraded this week to "download historical data for anything it finds from the broker in any time frame", and the candles "will be saved separately in path /srv/data/ folder properly categorised". OHLC is wanted because "it will be easier to do calculation and read operations … on ohlc data rather than every second data"; the seconds stay for the detail within a minute, and a run chooses one or the other (ENG-3), or both (ENG-4).

**tickvault's current historical design** (`docs/40-historical/historical-data.md` in `~/PROJECTS/market_data_dwndr`, read 2026-10-29):

- Kite's historical API: `GET /instruments/historical/{instrument_token}/{interval}?from&to&oi=1`, candles `[timestamp, open, high, low, close, volume, oi?]`.
- Intervals `minute`, `3minute`, `5minute`, `10minute`, `15minute`, `30minute`, `60minute`, `day`, each with its own maximum request span (60 to 2,000 days).
- **Stored in the live `.bin` format** under `MARKET_DATA/INDICES_HIS/<INDEX>/<date>.bin` and `STOCKS_HIS/<date>.bin`: one frame per candle timestamp, the chain or stock matrix schema reused, **bid, ask and depth written as `0`** because candles do not have them.

That design has three problems for a backtest: **the timeframe is not in the path or the header**, so a 1-minute and a 5-minute file of the same day cannot be told apart; **a `0` bid or ask is a value that was never captured**, which RULES.md rule 5 forbids reading as a price; and **the live schemas' `ohlc_*` columns mean the exchange's day OHLC**, so reusing them for a candle's own OHLC gives one column two meanings. Row 18 asks which layout the upgrade writes.

## 2. What a backtest needs from candle files

| Need | Why |
| --- | --- |
| **The timeframe, explicit,** in the path and the header | the run's `timeframe` picks files; nothing is inferred from timestamps |
| **The instrument's identity:** exchange, segment, tradingsymbol, kind (index, equity, future, CE, PE), underlying, expiry, strike, the broker's token | to map each file to a security id (SID-2) without a live instrument dump; Kite recycles tokens, so the token alone is not identity |
| **OHLC, volume, open interest,** integers | prices in paise like the archive (i64), volume and OI as counts (u64); OI marked absent for instruments that have none |
| **Nothing written that was not received** | no `0` for a missing field, no candle synthesised for a minute without trades: a missing candle is a gap (rule 5) |
| **The timestamp convention,** stated | Kite stamps a candle with its **start** in IST; the file must say so, and the reader turns it into the candle's close for look-ahead (rule 6: a bar is visible only after its last second) |
| **The adjustment basis,** stated | whether equity prices are adjusted for splits and bonuses, and whether a future is a single contract or a continuous series |
| **Every timeframe Kite offers,** for every instrument tickvault finds | the run may ask for any of them; the reader never resamples one into another without saying so (derived bars are BAR-3's, from seconds, and labelled) |
| **Days and ranges discoverable without reading every file** | the run setup shows which days have candles for an instrument |

## 3. The proposed contract (row 18)

A proposal for tickvault, in tickvault's own conventions (little-endian, `[u32 payload_len][payload]` framing, a header frame then data frames, whole-file zstd level 17, [tickvault-archive](../reference/tickvault-archive.md)).

### Layout

```
/srv/data/DATA_DOWNLOADER/CANDLES/                    beside ARCHIVE/, owned by tickvault (uid 10001), read-only here
  <timeframe>/                                        1m 3m 5m 10m 15m 30m 60m 1d
    <segment>/                                        INDICES  NSE  NFO-FUT  NFO-OPT  BFO-FUT  BFO-OPT
      <underlying>/                                   NIFTY, BANKNIFTY, SENSEX, … ; a stock's tradingsymbol for NSE and stock F&O
        <instrument file>
```

| Segment | Instrument file | One file holds |
| --- | --- | --- |
| `INDICES`, `NSE` (equity) | `<YYYY-MM>.bin.zst` | one calendar month of the index or the stock |
| `NFO-FUT`, `BFO-FUT` | `<expiry YYYY-MM-DD>.bin.zst` | one futures contract, its whole life |
| `NFO-OPT`, `BFO-OPT` | `<expiry YYYY-MM-DD>/<strike paise><CE|PE>.bin.zst` | one option contract, its whole life |

Timeframe folder names map to Kite's intervals: `1m`=`minute`, `3m`=`3minute`, `5m`=`5minute`, `10m`=`10minute`, `15m`=`15minute`, `30m`=`30minute`, `60m`=`60minute`, `1d`=`day`. A stock's tradingsymbol never touches a path unescaped: `M&M` becomes `M%26M` (percent-encoding of everything outside `[A-Za-z0-9._-]`), and the header keeps it verbatim. A file is written as `.<name>.tmp` and renamed when complete, as tickvault's archive does; dotfiles are skipped by the reader.

### Header (tag 0)

```
u32     tag                 = 0
u32     schema_version      = 1
String  timeframe           "5m"
u32     step_seconds        300            (86400 for 1d)
String  timestamp_basis     "start"        (the candle's opening time, as Kite stamps it)
String  exchange            "NSE" | "NFO" | "BSE" | "BFO"
String  segment             "NFO-OPT"
String  kind                "INDEX" | "EQ" | "FUT" | "CE" | "PE"
String  underlying          "NIFTY"
String  tradingsymbol       "NIFTY25O2825000CE" (verbatim)
String  broker              "kite"
u64     instrument_token
u64     exchange_token
String  expiry              "2026-10-28" or "" (none)
u8      has_strike          then i64 strike_paise if 1
u8      has_lot_size        then u32 lot_size if 1
i64     tick_size_paise
u8      has_oi              1 when frames carry OI
String  price_adjustment    "none" | "split_bonus" | "unknown"
u8      continuous          1 for a continuous futures series, else 0
```

### Data frame (tag 1), one per candle

```
u32     tag                 = 1
u64     timestamp_unix_ms   (the candle's start, per timestamp_basis)
i64     open, high, low, close      paise
u64     volume
u64     oi                  present only when has_oi = 1
```

Frames are strictly ascending by timestamp, every timestamp aligned to the session (intraday: `(ts − 09:15:00 IST) mod step_seconds = 0`; `1d`: 00:00 IST of the day), and satisfy `low ≤ open, close ≤ high`. A minute with no trade has no frame.

### Summary (tag 2), optional, last

```
u32 tag = 2,  u64 frame_count,  u64 first_ts,  u64 last_ts,  String fetched_at (ISO 8601)
```

Written when the file is closed, so the reader can list ranges without decoding every frame; a file without one is still valid (the reader scans it).

### A manifest per timeframe (optional)

`CANDLES/<timeframe>/manifest.json`: per instrument file its path, header identity, first and last timestamp and frame count, rewritten atomically after each download job. With it the run setup lists availability in one read; without it the reader builds the same list by scanning headers and summaries and caches it under `/data/store/candles-index/` (the replay store's disk, rebuildable).

## 4. The reader: `ssp-core`'s `candles` module

- **Discover:** walk `/data/candles` (or read the manifests), parse paths, read headers (and summaries), build an index of `(security_id, timeframe) → [(file, first_ts, last_ts)]`. Refreshed when a file's mtime or size changes; tickvault's tree is never written (rule 4).
- **Map to security ids (SID-2):** each header gives the canonical key of [security-id-plan](security-id-plan.md) §2: `IDX:<exchange>:<underlying>`, `EQ:NSE:<tradingsymbol>`, `FUT:<exchange>:<underlying>:<expiry>`, `OPT:<exchange>:<underlying>:<expiry>:<strike paise>:<CE|PE>`. A key seen first in a candle file gets its id the same way as one seen in the archive, appended to the registry; the `instrument_token` is stored as an attribute with its days, never as identity. An option in candles and the same option in a chain file are **one security**.
- **Decode:** stream the zstd, check every frame (tag, length, ascending, aligned, `low ≤ open, close ≤ high`, `oi` present exactly when `has_oi`); **refuse** a file that fails, naming the file and the frame, never repair it (rule 5). Files are small (a month of 1-minute candles is about 8,000 frames), so a file is decoded whole and kept in an LRU cache in memory.
- **Serve:** `bars(security_id, timeframe, from, to)` returns candles whose **close** (`start + step_seconds`) is at or before the clock's time `to`, so a strategy at second *t* sees only finished candles (rule 6); a gap is returned as a gap. The simulator's OHLC mode and the hybrid mode use it ([simulator](../../engine/next/simulator.md) §2), as do the feed ([feed-api-plan](feed-api-plan.md)) and the dashboard's charts (`GET /api/v1/market/bars?source=candles`).
- **Never mix sources silently:** a candle series and a derived series (BAR-3) for the same security are different sources; every response names its source.

## 5. Until row 18 is answered

- `SSP_CANDLES_DIR` is empty and `/data/candles` is not mounted; the `candles` module reports `unconfigured`.
- OHLC and hybrid runs answer **`422 unconfigured` — "no candle data"** ([http-api](../../plans/next/http-api.md) §4); the dashboard disables those modes with the same words ([dashboard](../../plans/next/dashboard.md) §2).
- **The module is written against §3 but not shipped as finished** until tickvault's real files exist and a golden comparison against them passes. If tickvault writes another layout, this plan is revised to it (rule 20) and §3 moves to "Replaced" in the decisions file, not edited silently.

## 6. Tests

In `tests/core/candles/`:

- **Golden files from tickvault's writer** (copied to `tests/fixtures/candles/` by the operator, since the archive and candles are unreadable as `beonedge`; a few files per segment): every frame decodes, counts and first and last timestamps match tickvault's own summary or scan. A fixture written by this project's encoder from its own reading of the spec proves nothing on its own (RULES.md rule 12); hand-built malformed files are used only for the refusal tests.
- **Refusals:** a wrong tag, a short frame, a descending or duplicate timestamp, a misaligned timestamp, `high < low`, OI present when `has_oi = 0`, an unknown schema version: each refused with the file and frame named.
- **Look-ahead:** at second *t* a candle whose close is after *t* is never returned, including the day's last partial candle; the 1d candle of today is never visible today.
- **Identity:** the same option in a candle file and in a chain file gets one security id; a recycled `instrument_token` on another contract does not merge them.
- **Gaps:** a missing minute stays missing in `bars()` and in the feed's response.

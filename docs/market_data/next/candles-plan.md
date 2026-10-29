# Broker candles: a plan

**Status: proposed 2026-10-29 by the planning agent. Decided ([decisions.md](../decisions.md)):**
- **BAR-2:** OHLC candles come from tickvault's upgrade, not from the 1-second grid.
- **BAR-4:** the files follow §3's contract (its folders and its header), stored date-wise, one file per day.

**Nothing is built until tickvault has written real files** (the operator: "don't make this yet because i make the files then we will do it here"). The reader is then built here against them, and §3 is brought to what they hold. Names follow [architecture.md](../../plans/next/architecture.md): the reader is `ssp-core`'s `candles` module, and the files are mounted at `/data/candles` (`SSP_CANDLES_DIR`).

## 1. What tickvault will provide

**The operator, 2026-10-29:** tickvault is being upgraded this week to "download historical data for anything it finds from the broker in any time frame", and the candles "will be saved separately in path /srv/data/ folder properly categorised". OHLC is wanted because "it will be easier to do calculation and read operations … on ohlc data rather than every second data". The seconds stay for the detail within a minute, and a run chooses one or the other (ENG-3), or both (ENG-4).

**tickvault's current historical design** (`docs/40-historical/historical-data.md` in `~/PROJECTS/market_data_dwndr`, read 2026-10-29):

- It uses Kite's historical API, `GET /instruments/historical/{instrument_token}/{interval}?from&to&oi=1`, whose candles are `[timestamp, open, high, low, close, volume, oi?]`.
- The intervals are `minute`, `3minute`, `5minute`, `10minute`, `15minute`, `30minute`, `60minute` and `day`, each with its own maximum request span (60 to 2,000 days).
- **The candles are stored in the live `.bin` format** under `MARKET_DATA/INDICES_HIS/<INDEX>/<date>.bin` and `STOCKS_HIS/<date>.bin`: one frame per candle timestamp, reusing the chain or stock matrix schema, with **bid, ask and depth written as `0`** because candles do not have them.

That design has three problems for a backtest:
- **The timeframe is in neither the path nor the header,** so a 1-minute and a 5-minute file of the same day cannot be told apart.
- **A `0` bid or ask is a value that was never captured,** which RULES.md rule 5 forbids reading as a price.
- **The live schemas' `ohlc_*` columns mean the exchange's day OHLC,** so reusing them for a candle's own OHLC gives one column two meanings.

**The operator's answer (BAR-4, 2026-10-29):** "the path structure is good but i will be downloading and saving them anything i get, if there is 1 min data available then it will be stored date wise, one file per day." So §3's folders and header stand, and every file holds one trading day.

## 2. What a backtest needs from candle files

| Need | Why |
| --- | --- |
| **The timeframe, explicit,** in the path and the header | the run's `timeframe` picks files; nothing is inferred from timestamps |
| **The instrument's identity:** exchange, segment, tradingsymbol, kind (index, equity, future, CE, PE), underlying, expiry, strike, the broker's token | each file maps to a security id (SID-2) without a live instrument dump; Kite recycles tokens, so the token alone is not identity |
| **OHLC, volume, open interest,** integers | prices in paise like the archive (i64), volume and OI as counts (u64); OI marked absent for instruments that have none |
| **Nothing written that was not received** | no `0` for a missing field and no candle synthesised for a minute without trades: a missing candle is a gap (rule 5) |
| **The timestamp convention,** stated | Kite stamps a candle with its **start** in IST; the file must say so, and the reader turns it into the candle's close for look-ahead (rule 6: a bar is visible only after its last second) |
| **The adjustment basis,** stated | whether equity prices are adjusted for splits and bonuses, and whether a future is a single contract or a continuous series |
| **Every timeframe Kite offers,** for every instrument tickvault finds | the run may ask for any of them; the reader never resamples one into another without saying so (derived bars are BAR-3's, from seconds, and labelled) |
| **Days and ranges discoverable without reading every file** | the run setup shows which days have candles for an instrument |

## 3. The contract (BAR-4)

The contract, in tickvault's own conventions: little-endian, `[u32 payload_len][payload]` framing, a header frame then data frames, and whole-file zstd level 17 ([tickvault-archive](../reference/tickvault-archive.md)). The operator accepted its folders and its header, and set the file to one trading day. **What tickvault actually writes wins:** when its files exist, this section is corrected to them (rule 20) before the reader is written.

### Layout

```
/srv/data/DATA_DOWNLOADER/CANDLES/                    beside ARCHIVE/, owned by tickvault (uid 10001), read-only here
  <timeframe>/                                        1m 3m 5m 10m 15m 30m 60m 1d, and any other timeframe tickvault gets
    <segment>/                                        INDICES  NSE  NFO-FUT  NFO-OPT  BFO-FUT  BFO-OPT
      <underlying>/                                   NIFTY, BANKNIFTY, SENSEX, … ; a stock's tradingsymbol for NSE and stock F&O
        …/<YYYY-MM-DD>.bin.zst                        one trading day
```

| Segment | Path under `<underlying>/` | One file holds |
| --- | --- | --- |
| `INDICES`, `NSE` (equity) | `<YYYY-MM-DD>.bin.zst` | one trading day of the index or the stock |
| `NFO-FUT`, `BFO-FUT` | `<expiry YYYY-MM-DD>/<YYYY-MM-DD>.bin.zst` | one trading day of one futures contract |
| `NFO-OPT`, `BFO-OPT` | `<expiry YYYY-MM-DD>/<strike paise><CE\|PE>/<YYYY-MM-DD>.bin.zst` | one trading day of one option contract |

- **One instrument per file,** since the header below carries one instrument's identity. If tickvault puts every instrument of an underlying in one file per day, the header becomes a list of identities and each frame names its row, as tickvault's matrix files do. §3 is then revised to that, not read around it.
- **The `1d` timeframe** follows the same rule, so its file holds that day's single candle. If tickvault keeps daily candles otherwise, the reader follows.
- **Timeframe folder names** map to Kite's intervals: `1m`=`minute`, `3m`=`3minute`, `5m`=`5minute`, `10m`=`10minute`, `15m`=`15minute`, `30m`=`30minute`, `60m`=`60minute`, `1d`=`day`.
- **A stock's tradingsymbol never touches a path unescaped:** `M&M` becomes `M%26M` (percent-encoding of everything outside `[A-Za-z0-9._-]`), and the header keeps it verbatim.
- **A file is written as `.<name>.tmp` and renamed when complete,** as tickvault's archive does; the reader skips dotfiles.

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

Each file's frames must satisfy all of these:
- strictly ascending by timestamp;
- every timestamp on the file's trading date (IST, from its name);
- every timestamp aligned to the session (intraday: `(ts − 09:15:00 IST) mod step_seconds = 0`; `1d`: 00:00 IST of the day);
- `low ≤ open, close ≤ high`.

A minute with no trade has no frame.

### Summary (tag 2), optional, last

```
u32 tag = 2,  u64 frame_count,  u64 first_ts,  u64 last_ts,  String fetched_at (ISO 8601)
```

It is written when the file is closed, so the reader can list ranges without decoding every frame. A file without one is still valid; the reader scans it.

### A manifest per timeframe (optional)

`CANDLES/<timeframe>/manifest.json` lists, per file, its path, header identity, trading date and frame count, rewritten atomically after each download job.
- **With it,** the run setup lists availability in one read.
- **Without it,** `ssp-app`'s `candles` module builds the same list by scanning paths and headers, and writes it under `/data/store/candles-index/` (the replay store's disk, rebuildable). `ssp-feed` mounts the store read-only and only reads that index; it never builds it.

## 4. The reader: `ssp-core`'s `candles` module

Written only once tickvault's files exist (BAR-4); this is how it will work.

- **Discover** (in `ssp-app` only; the feed reads the result): walk `/data/candles` (or read the manifests), parse the paths, read the headers, and build an index of `(security_id, timeframe) → [(trading date, file)]`. It is refreshed when a folder's mtime changes; tickvault's tree is never written (rule 4).
- **Map to security ids (SID-2):** each header gives the canonical key of [security-id-plan](security-id-plan.md) §2:
  - `IDX:<exchange>:<underlying>`;
  - `EQ:NSE:<tradingsymbol>`;
  - `FUT:<exchange>:<underlying>:<expiry>`;
  - `OPT:<exchange>:<underlying>:<expiry>:<strike paise>:<CE|PE>`.

  A key seen first in a candle file gets its id the same way as one seen in the archive, appended to the registry. The `instrument_token` is stored as an attribute with its days, never as identity. An option in candles and the same option in a chain file are **one security**.
- **Decode:**
  - Stream the zstd and check every frame: tag, length, ascending, on the file's date, aligned, `low ≤ open, close ≤ high`, and `oi` present exactly when `has_oi`.
  - **Refuse** a file that fails, naming the file and the frame; never repair it (rule 5).
  - A day's file is small (a 1-minute day is at most 390 frames, 09:15 to 15:45, the longest session in force from 2026-12-07), so it is decoded whole, and a run's days are kept in an in-memory LRU cache.
- **Serve:** `bars(security_id, timeframe, from, to)` returns the candles whose **close** (`start + step_seconds`) is at or before the clock's time `to`, across as many daily files as the range needs. A strategy at second *t* therefore sees only finished candles (rule 6), and a gap is returned as a gap. Its users:
  - the simulator's OHLC mode and the hybrid mode ([simulator](../../engine/next/simulator.md) §2);
  - the feed ([feed-api-plan](feed-api-plan.md));
  - the dashboard's charts (`GET /api/v1/market/bars?source=candles`).
- **Never mix sources silently:** a candle series and a derived series (BAR-3) for the same security are different sources, and every response names its source.

## 5. Until tickvault has written the files

- `SSP_CANDLES_DIR` is empty and `/data/candles` is not mounted; the `candles` module reports `unconfigured`.
- OHLC and hybrid runs answer **`422 unconfigured` — "no candle data"** ([http-api](../../plans/next/http-api.md) §4), and the dashboard disables those modes with the same words ([dashboard](../../plans/next/dashboard.md) §2). The feed answers the same for `source=candles` ([feed-api-plan](feed-api-plan.md) §4).
- **No candle reader is written yet.** When tickvault's files exist:
  1. The operator copies a few files of each segment and timeframe as fixtures.
  2. §3 is corrected to what they hold (rule 20). A change to the decided contract is recorded in the decisions file, not made silently.
  3. The module is built and tested against those files (§6), then mounted.

## 6. Tests

In `tests/unit/core/candles/` (the feed's answer to a gap, in `tests/integration/feed/`), written against tickvault's real files:

- **Golden files from tickvault's writer.** These are copied to `tests/fixtures/candles/` by the operator, since the candles are unreadable as `beonedge`; a few days per segment and timeframe. Every frame decodes, and the counts and first and last timestamps match tickvault's own summary or scan. A fixture written by this project's encoder from its own reading of the spec proves nothing on its own (RULES.md rule 12); hand-built malformed files are used only for the refusal tests.
- **Refusals.** Each of these is refused with the file and frame named:
  - a wrong tag or a short frame;
  - a descending or duplicate timestamp;
  - a timestamp off the file's date, or misaligned;
  - `high < low`;
  - OI present when `has_oi = 0`;
  - an unknown schema version.
- **Look-ahead:** at second *t*, a candle whose close is after *t* is never returned, including the day's last partial candle; today's 1d candle is never visible today.
- **Identity:** the same option in a candle file and in a chain file gets one security id; a recycled `instrument_token` on another contract does not merge them.
- **Across days:** a range spanning several daily files returns their candles in order, with no candle lost or repeated at a day boundary.
- **Gaps:** a missing minute stays missing in `bars()` and in the feed's response.

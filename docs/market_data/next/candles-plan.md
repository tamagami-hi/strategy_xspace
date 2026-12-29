# Broker candles: a plan

**Status: proposed 2026-10-29 by the planning agent; §3 to §6 rewritten 2026-12-07 for D73 to the files that exist, the FYERS backfill's (SRC-10, SRC-11, BAR-5, BAR-6). Decided ([decisions.md](../decisions.md), `docs/records/decisions.json`):**
- **BAR-2:** OHLC candles come from files saved beside the archive, not from the 1-second grid.
- **BAR-4:** one file per day, the timeframe in the path and the header. Its proposed layout (§3 as it stood until 2026-12-07) was never written; the files follow SRC-11's folders and BAR-5's and BAR-6's schemas instead.
- **BAR-5, BAR-6:** the candle schema and the candle-chain schema, §3.

**The files exist now.** `tools/fyers` writes them on `beonedge` under `/srv/data/DATA_DOWNLOADER/OHLC` ([fyers-historical-data](../reference/fyers-historical-data.md)), and tickvault's later end-of-day save writes the same schemas (BAR-5). §1 and §2 are the plan as it stood when tickvault was to write them. **D73 builds the reader and shows candle days in the replay,** with no strategy (E3 adds a manual book, E1 a strategy); C1 and E1 build the `ohlc` and `hybrid` runs on the same reader (§4); `bars()` across days is not built; the feed serves the candles to other programs (E29, [feed-api-plan](feed-api-plan.md)). Names follow [architecture.md](../../plans/next/architecture.md): the reader is `ssp-core`'s `candles` module, and the files are mounted read-only at `/data/candles` (`SSP_CANDLES_DIR`).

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
| **The instrument's identity:** exchange, segment, tradingsymbol, kind (index, equity, future, CE, PE), underlying, expiry, strike, the broker's token | each file's rows map to a key (SID-8) without a live instrument dump; Kite recycles tokens, so the token alone is not identity |
| **OHLC, volume, open interest,** integers | prices in paise like the archive (i64), volume and OI as counts (u64); OI marked absent for instruments that have none |
| **Nothing written that was not received** | no `0` for a missing field and no candle synthesised for a minute without trades: a missing candle is a gap (rule 5) |
| **The timestamp convention,** stated | Kite stamps a candle with its **start** in IST; the file must say so, and the reader turns it into the candle's close for look-ahead (rule 6: a bar is visible only after its last second) |
| **The adjustment basis,** stated | whether equity prices are adjusted for splits and bonuses, and whether a future is a single contract or a continuous series |
| **Every timeframe Kite offers,** for every instrument tickvault finds | the run may ask for any of them; the reader never resamples one into another without saying so (derived bars are BAR-3's, from seconds, and labelled) |
| **Days and ranges discoverable without reading every file** | the run setup shows which days have candles for an instrument |

## 3. The contract: the FYERS files as written (BAR-5, BAR-6, SRC-11)

This section restates [fyers-historical-data](../reference/fyers-historical-data.md) ("The folders", "The candle files", "The chain files") for the reader, checked against the writers in `tools/fyers`: `candles.py` (BAR-5), `chainfile.py` (BAR-6), `groups.py` (the paths) and `dayfile.py` (the write). **What the writers write wins:** where this section and they differ, this section is corrected (rule 20) before the reader changes.

### Where the files are

- **The root** is `/srv/data/DATA_DOWNLOADER/OHLC` on `beonedge` (SRC-11), mounted read-only at `/data/candles` (`SSP_CANDLES_DIR`), the whole OHLC root and nothing above it. Nothing in this repository but `tools/fyers` writes, moves, renames or chmods anything under it, as rule 4 holds for the archive. `_raw/`, `_coverage/` and `_state/` are the downloader's, and the reader never opens them.
- **Modes:** the files belong to `beonedge` and are written under its umask 0002: folders 775, files 664 (checked on `beonedge` on 2026-12-07). The containers run as uid 10001, which reads them as "other", so every folder on a day's path needs o+rx and every day file o+r. The test stack checks this before it starts (D73 task 13).
- **D73 reads three folders of `1MIN/`:**

```
/data/candles/1MIN/
  CHAIN/<EXCHANGE>/<NAME>/<YYYY>/<YYYY-MM-DD>.bin.zst   an index's chain day: candle-chain v1 (BAR-6 for NIFTY and SENSEX, BAR-7 for every other index with F&O)
  INDEX/<EXCHANGE>/<NAME>/<YYYY>/<YYYY-MM-DD>.bin.zst   an index's spot day: candles v2 (v1 still read), one instrument; India VIX is INDEX/NSE/INDIAVIX
  EQUITY/<EXCHANGE>/<YYYY>/<YYYY-MM-DD>.bin.zst         every stock's cash candles that day: candles v2 (v1 still read), one instrument per stock
```

  `FUTURES/` (BAR-5 files with the segment `FUTURES`), a stock's `CHAIN/` files (BAR-7: its options with its own cash candle as the spot; a stock's candle day opens from its EQUITY row in D73), `FNO/` (the all-strike files written before BAR-6 and BAR-7, kept and no longer written), and the coarser timeframes (`3MIN/` to `240MIN/`, `1DAY/`, `1MONTH/`) are not read in D73. Since then, a candle replay day reads its `1MIN/FUTURES` file (E3 T9), an `ohlc` run reads `3MIN/` to `60MIN/` (E1 T2), and the market scan lists every folder from `1MIN/` to `240MIN/` by name, but `1DAY/` and `1MONTH/`, reading only the header of each new `1MIN/EQUITY` day ([instrument-keys-plan](instrument-keys-plan.md) §3, §5).
- **`1MIN/EXPIRY/` is not read by StrategySpace yet** (SRC-26, E26 T6): `EXPIRY/<EXCHANGE>/<NAME>/<YYYY>/<YYYY-MM-DD>/<EXPIRY>.bin.zst` holds NIFTY's and SENSEX's chain days at every expiry beyond the nearest, in `candle-chain` version 1 ([fyers-historical-data](../reference/fyers-historical-data.md), "The expiry files"). No `Segment` names the folder, so the calendar, the catalogue, the feed and the market scan pass over it, and every rule here that takes one expiry a day holds. Trading those expiries is not decided.
- **The names in a path:**
  - `<EXCHANGE>` is `NSE` or `BSE`. The reader finds an underlying's exchange with the classifier (`exchange::exchange_of`); an unclassified name has no folder and no days.
  - `<NAME>` is the group's master name made safe: each character outside `A-Z`, `a-z`, `0-9`, `.`, `_` and `-` becomes `_` (`names.folder_name`), so `NIFTY` is `NIFTY` and `M&M` is `M_M`. The header keeps the master's name verbatim. The reader turns a catalogue name into its folder by the same rule.
  - `<YYYY>` is the day's year. A day file under another year's folder is skipped and counted as `wrong_year`.
  - **A day file is exactly `<YYYY-MM-DD>.bin.zst`.** The writer writes `<YYYY-MM-DD>.bin.zst.partial` and renames it over the day file once whole (`dayfile.write_bytes`), so the reader skips and counts every `.partial` (`partial`) and every other name (`misnamed`) and never opens either. A day written again replaces its file by that rename, so a reader that has the old file open reads it whole.
- **What a day has:** an index day has a chain when its CHAIN file exists, a spot when its INDEX file exists, and VIX when `INDEX/NSE/INDIAVIX/<YYYY>/` holds that day. A day with a spot and no chain is **spot-only**. On `beonedge` on 2026-12-07 `1MIN/` held 123,121 INDEX files, 2,170 EQUITY files and no CHAIN or FUTURES file (the stage 1 rerun of `frames` that writes them had not run), so every index day was spot-only then; the chain and futures files have been written since.

### What both schemas share

- **Framing,** tickvault's: one zstd stream (level 17, the content checksum on) holding `[u32 length][payload]` records. The first record is the header (its payload starts `u32 tag = 0`); each later one is a data frame (`u32 tag = 1`). Integers are little-endian; a `String` is a `u64` byte count and UTF-8; a `Vec<T>` is a `u64` count and the elements; prices are `i64` paise, volume and open interest `u64`, IV and the Greeks `f64`.
- **Telling the schemas apart:** every file starts with `u32 tag = 0`, `u32 schema_version`, then a `String` naming its schema: `"candles"` (versions 1 and 2) or `"candle-chain"` (version 1). Each version counts within its own name, and each reader refuses the other schema's file.
- **The stamp:** `timestamp_unix_ms` is the candle's **start**, FYERS' epoch second × 1,000, on a whole minute of the file's IST date. A `1MIN` candle covers [start, start + 60 s), and **it is visible from its close, start + 60 s**, never before (rule 6: a bar is visible only after its last second). The 09:15 candle is first seen at 09:16:00, not at 09:15:59. `step_seconds` is 60 for `1MIN`.
- **The flags,** one `u8` per instrument per frame: 1 the candle exists (its four prices are known together, each a whole number of paise), 2 its volume is known, 4 its open interest, 8 its IV, 16 its delta, 32 its gamma, 64 its theta, 128 its vega. **A value whose flag is off is written as 0 and means nothing:** the reader gives it as unknown (`None` in Rust, `null` in JSON), never as 0 (rule 5). A minute in which no instrument has a candle has no frame; an instrument with no candle in a frame's minute has flags 0 there.
- There is no bid, ask or depth field in either schema, so nothing in them can be read as a quote.

### `candles` (BAR-5), versions 1 and 2

The header (tag 0):

```
u32     tag              = 0
u32     schema_version   = 2                    (1 before D69 task 9)
String  schema           "candles"
String  timeframe        "1MIN"
String  period           "2024-03-28"           the trading day
String  segment          "INDEX" | "EQUITY" | "FUTURES" | "FNO"
String  exchange         "NSE" | "BSE"
String  name             the master's name: "NIFTY", "INDIAVIX"; "" for EQUITY
String  source           "fyers"
Vec     instruments      each: String symbol    "NSE:NIFTY50-INDEX", "NSE:M&M-EQ"
                               String kind      "index" | "equity" | "future" | "option"
                               String expiry    "" or "2024-03-28"
                               i64    strike_paise   0 when none
                               String side      "CE" | "PE" | ""
```

A data frame (tag 1), one per minute in which any instrument has a candle; every vector holds one value per header instrument, position *i* being instrument *i*:

```
u32       tag = 1
u64       timestamp_unix_ms                   the candle's start
u64       sequence                            0, 1, 2, … in file order (read, never relied on)
Vec<u8>   flags
Vec<i64>  open, high, low, close              paise
Vec<u64>  volume, oi
Vec<f64>  iv, delta, gamma, theta, vega       version 2 only; iv in percent, as FYERS gives it
```

A version 1 file has the first seven vectors only: its IV and Greeks are unknown, and flag bits 8 to 128 are bits it does not define. A stock in an EQUITY file is the instrument whose `symbol` is `NSE:<tradingsymbol>-EQ` and whose `kind` is `equity` (`NSE:RELIANCE-EQ`, `NSE:M&M-EQ`).

### `candle-chain` (BAR-6), version 1

The header (tag 0):

```
u32     tag              = 0
u32     schema_version   = 1
String  schema           "candle-chain"
String  timeframe        "1MIN"
String  trading_date     "2024-03-28"
String  exchange         "NSE" | "BSE"
String  underlying       the root an option's symbol starts with: "NIFTY", "SENSEX", "BANKNIFTY", "M&M"
String  expiry_date      the nearest expiry on or after the day (the day's own on an expiry day)
String  source           "fyers"
String  spot_symbol      "NSE:NIFTY50-INDEX", "BSE:SENSEX-INDEX"; a stock's cash symbol, "NSE:RELIANCE-EQ"
String  vix_symbol       "NSE:INDIAVIX-INDEX" in every chain
i64     atm_strike_paise the day's ATM, from its first spot candle
```

There is no risk-free rate: FYERS gives the IV and the Greeks.

A data frame (tag 1), in tickvault's order:

```
u32   tag = 1
u64   timestamp_unix_ms        the candle's start
u64   sequence
spot  u8 flags, i64 open, high, low, close, u64 volume       flags 1 and 2 only; no open interest
vix   the same
calls 12 vectors: flags (u8); open, high, low, close (i64); volume, oi (u64); iv, delta, gamma, theta, vega (f64)
      strikes: Vec<i64> paise, strictly ascending, 1 to 101 of them, the same in every frame of the day
puts  12 vectors, as calls
```

Position *i* of every side's vectors is `strikes[i]`. A frame is written for every minute in which the spot, VIX or any strike of the axis has a candle, and it ends at its last vector. The chain names no option's symbol: a leg is its strike, its side and the header's expiry.

### What the reader refuses (rule 5)

Nothing is repaired. Each refusal names the file, and a frame's its stamp or its position.

- **The whole file,** and nothing of it is served:
  - a zstd error or a failed content checksum;
  - an empty stream, or a first record that is not a header (its tag is not 0);
  - a `schema_version` its schema does not have, or the other schema's name;
  - a header that disagrees with its path: the timeframe not the timeframe folder, the day not the file's name, the segment (`candles`) not the segment folder, the exchange not the exchange folder, or the name made safe not the name folder;
  - a torn tail: a length prefix cut short, or one that promises more bytes than the stream holds.
- **One frame,** left out and counted by kind, the rest of the file served:
  - a payload shorter than its vectors need, or with bytes after its last vector;
  - a vector whose length is not the header's instrument count (`candles`) or the frame's strike count (`candle-chain`);
  - a stamp equal to or before the last kept frame's, a stamp not on a whole minute, or one off the file's IST date;
  - a value not 0 whose flag is off;
  - a flag bit the schema does not define: above 2 on a chain's spot or VIX candle, above 4 in a version 1 file;
  - strikes not strictly ascending, none, more than 101, or not the axis of the day's first kept frame.

### Candle days, from names alone

`ssp-core::candles` lists an underlying's candle days from the tree's names, without opening a file:
- **An index** (a name the catalogue lists as one, an index only the candle files hold a chain of among them, SRC-13): the dates of the files under `CHAIN/<EXCHANGE>/<NAME>/` and `INDEX/<EXCHANGE>/<NAME>/`, each with whether it has a chain, a spot and VIX. A day is listed when it has a chain or a spot.
- **A stock:** the dates of `EQUITY/NSE/` whose header lists it (`NSE:<name>-EQ`, kind `equity`), plus the dates of its own `CHAIN/NSE/<folder>/` if it trades F&O. `ssp-app` reads each EQUITY day's header once, in the background, and keeps the stocks it lists (`candles::equity`); a day not read yet, or whose header is refused, is unknown for every stock, never absent (rule 5). A stock is named from the headers, never from a folder's name, since a folder name turns `&` into `_`.
- **Skipped and counted:** `partial`, `misnamed` and `wrong_year`, as above. A folder that cannot be listed is named, and its days are missing. An unclassified name gets no days, with the reason.

## 4. The reader: `ssp-core`'s `candles` module

**D73 builds it for the replay, with no strategy (E3 adds a manual book and a day's futures, E1 T15 a strategy):**
- **Decode** §3's files as a zstd stream, checking every frame as it comes, and hold only the rows asked for: of an EQUITY day, about 2,000 stocks, the one stock's row.
- **A candle day as the replay's columns:** a chain day becomes the replay's `DayColumns` through `archive::chain::assembly::DayAssembly`; a spot-only day holds the spot from its INDEX file and VIX from India VIX's INDEX file of the day, with no legs; a stock's day becomes a one-row STOCKS `MatrixDay` through `MatrixAssembly` and `SourceDays::new`. **Each frame is stamped at its candle's close,** start + 60 s, so the replay's clock, state, chain view and series run unchanged and see nothing before a close (rule 6). The spot's, VIX's and each leg's last price is the candle's close; open, high, low, volume and open interest are kept beside it for the series; an unknown value stays `None`; the strike axis and the expiry are the header's.
- **Keys** (SID-8 to SID-10, E9, [instrument-keys-plan](instrument-keys-plan.md) §5; SID-4's candle registration of E4 T3 is retired): a candle day's contracts are named by their keys, spelled from the contract as an archive day's are, so one contract has one key in both sources and at every timeframe; a stock's options are `SOPT` (SID-10). The market scan reads no candle file to build the catalogue but each new 1MIN EQUITY header, which it keeps as a `candle` scan record of the day's stocks. A candle replay day reads no scan record; its chain sides, orders and fills name each contract's key, and its series name the FYERS symbol where the file has one.
- **Never mix sources:** a candle day reads only candle files, even on a date the archive holds as well, and every answer about it says `"source": "candles"`.
- **`ssp-app check candles`** decodes a folder's files and reports frames, refusals by kind, bytes, decode time and `VmHWM`, exiting 1 when a file is refused.

**C1's first part, the `ohlc` run (SIM-16, planned 2026-12-08; [simulator](../../engine/next/simulator.md) §2, "An OHLC run"), adds to it:**
- **A path day** (`candles::path`, `path_day`, `path_source`): a chain day walked as four frames a minute, the open, the two extremes in the spot's order and the close, stamped at the minute's start *s* + 15, 30, 45 and 60 s, each option taking its high or low by its side at the spot's extreme frames; built through `DayAssembly` like D73's replay day, last prices only, and opened through `Opens` over the candle calendar. A flagged-off or missing candle leaves its instrument unknown at all four frames. The `colour` order, which read the minute's close (RA-C5), is withdrawn for `adverse`, each leg's own worse extreme first by its side (SIM-33, [simulator](../../engine/next/simulator.md) §2 "The path"), and a book of two or more legs in one spot order, the worse for the book (SIM-38); no order reads the close. Its size follows `DayColumns`' formula ([simulator](../../engine/next/simulator.md) §2) with the last price alone, and under `adverse` each contract's high and low beside it: a 101-strike, 375-minute day of 1,500 frames is under 2 MiB, and under 4 MiB under `adverse`.
- **`chain_header`** (`candles::read`): a day's header record alone, for the catalogue's chain expiries and lots without decoding the frames.
- **FYERS IV** (`candles::iv`): each minute's IV by strike and side, unknown where its flag is off, for an `ohlc` run's `atm_iv` in the `fyers` form.
- **Minute rows from a path day** (`market_table::minutes::minute_rows`): spike's per-minute table worked from the candle files for the run alone, each minute's close, never stored and never mixed with the archive's.
- **An `ohlc` run names its instruments by their keys** (SID-8), in its fills, trades and events at `ssp_schema` 2, as every run does ([instrument-keys-plan](instrument-keys-plan.md) §4); it writes no `instruments.json`, and the runs written before E9 were removed by the fresh start (REL-5).

**C1's later part, E1 (2026-12-11 to 14), adds to it:**
- **Every run kind on candles** (E1 T1): a sweep's trials, a walk-forward's windows and a hold-out's spend open their days through the same path source as a single `ohlc` run (`backtest::candle_trials`).
- **The coarser folders** (E1 T2): `candles::names::Timeframe::of_bar` maps a run's `bar_timeframe` (`1m`, `3m`, `5m`, `10m`, `15m`, `30m`, `60m`) to its folder, `1MIN` to `60MIN`, and `1d` to none, since no run reads the 1-day files; `calendar::index_days_at` lists an underlying's days in one timeframe's folder, and `PathSource::at` walks that folder's bars: each bar's four frames a quarter of the bar apart (`path_day::FrameGrid`), the bars on the grid from 09:15 IST, a day whose candles start off it refused (`path_day::off_grid`), its file named. A day the `1MIN` chain file holds is built from it whatever the timeframe's own folder holds, and the timeframe's own file is read only where no `1MIN` file exists (BAR-8 as restated by Q181, `candles::built`): each bar from 09:15 the minutes it holds, flagged partial where a minute is missing, the day's last bar short where the close cuts it, its frames inside the session, and the whole run's basis and each such day's `candle_bars` event say so; a day held only at another coarse folder is left out, naming it.
- **Holds** (E1 T4): a BTST or positional position is carried from one path day to the next, and an option held to expiry settles on the spot proxy worked from the day's 1MIN closes: the mean of the 30 one-minute closes from 15:00 to 15:30, rounded as SIM-7 says and flagged approximate, its event counting minutes captured out of 30, a coarser run reading the same 1MIN file (SIM-25, `sim::proxy::minute_proxy`) ([simulator](../../engine/next/simulator.md) §2, "Holds").
- **Bars on candles** (E1 T8, SPEC-26): `bar()` in an `ohlc` run whose timeframe is a whole number of the run's bars, built by BAR-8's code from the run's own bars and seen from its closing frame, so `vwap(bar(…))` works on candles.
- **The option sale floor** (E1 T9, SIM-27 as restated in round 6): every option sale on candles, index or stock, NSE or BSE, has a floor: Dhan's tick where that day's file lists the contract, else NSE's rule by the stock's last price before the sale (its equity candles, else its future's), else 1 paisa flagged "tick unknown"; a view's slippage percentage stops at the same floor (SIM-26); NSE's `BidIntrvl` from `tick_sizes` stands between Dhan's tick and the rule, and gives an NSE future its tick (SIM-35); equity has none.
- **A stock strategy** (E1 T3, PRJ-17, row 160, Q186, Q187): its equity legs from the day's `EQUITY` file, its futures from its own `FUTURES` folder (NSE's, else BSE's) and its options from its own `CHAIN` folder (SID-5), each day the stock's calendar holds a file its legs read (`candles::stock_source`, `backtest::stock_candle_dates`), at every timeframe, its bars built from its minutes (`candles::stock_bars`); its VWAP and a bar's volume read the equity's minute volume (`candles::stock_traded`), with an option leg too (Q218), and it reads India VIX from its own minute file, with an option leg or without (`candles::stock_vix`, Q219), as does an index run whose VIX `origin` names another index; stock options take their own lot and charge rows, entered once the seed step has run after the deploy's health gate (ENG-13; migration 0018 only widens the kind checks).
- **The hybrid mode** (E1 T5, ENG-12, Q199 to Q201): one range in date order, each archived day per second and each other day the candles hold on its path day, the type named first winning a day both hold, positions carried across a change of source, an index or a stock strategy, in a run, a sweep, a walk-forward or a hold-out's spend (`backtest::run_hybrid`, `hybrid_days`, `hybrid_stock`).
- **A replay on a candle day** (SIM-28, round 6): it follows a strategy, a stock's included (J9, Q223), by that day's minutes-only run's rules, labelled as minute data (`backtest::candle_replay`). A `hybrid` run's day opens from the source its daily row names (Q224).

**Not built:** `bars(key, timeframe, from, to)` returning the candles whose close is at or before the clock's `to`, across as many daily files as a range needs, a gap returned as a gap (`GET /api/v1/market/bars?source=candles` answers one day at a time since PRJ-26, [http-api](../../plans/next/http-api.md) §8); and Black-76 on a stock's chain (`greeks::frame_pricing_by` finds the exchange of an index alone), so a stock's `black76` `atm_iv`, delta strike rule and delta stop, and the Greeks its chain would compute, read unknown (`unclassified`). The feed's `candles` reads the files across days, by its own page walker (E29 T3 to T5, [feed-api-plan](feed-api-plan.md)). A candle series and a derived series (BAR-3) of one instrument stay different sources, each answer naming its own.

## 5. What answers what, until each part is built

- **With `SSP_CANDLES_DIR` unset** (the live stack mounts the root since E2 T4), `GET /api/v1/market/candle-days` and a replay asked for `"source": "candles"` answer **`422 unconfigured` "no candle data"** ([http-api](../../plans/next/http-api.md) §7, §8), and the picker offers no candle day. Everything else works.
- **A strategy on a candle replay day** was refused at first (SIM-16). Since H3 (SIM-28) it is walked as that day's one-day `ohlc` run walks it, with the run's `bar_timeframe` and `candles` settings, and gives that run's fills, events and figures ([http-api](../../plans/next/http-api.md) §7 "Candle days"); without a strategy the day takes a manual book (E3).
- **IV and VWAP lines on a candle day** are worked from the minute bars (ANA-38, E4 T1) and say so (`"worked_from": "minutes"`, [http-api](../../plans/next/http-api.md) §7); the straddle and IV lines draw as minute candles (BAR-9), and the chain, the payoff, the delta stops and the delta alerts show our own IV and delta from the closes on every day, never those FYERS saved in the candle (SRC-16).
- **An `ohlc` run** answers `422 unconfigured` "no candle data" only while `SSP_CANDLES_DIR` is unset; a `hybrid` run (E1 T5, ENG-12) runs each day on the type its `candles.prefer` names first (PRJ-17, Q199) and each other day on the other source, an index strategy or a stock's future and equity legs (Q201), an expression with memory starting again at each change of source (Q200), a hybrid sweep's trials, walk-forward's windows and hold-out's spend each the hybrid run of their own values, the windows cut from the days either source holds (Q201) (a stock's future, equity and option legs run on candles since E1 T3) ([http-api](../../plans/next/http-api.md) §4). Run setup and sweep setup offer an `ohlc` run where the range holds minute candles an ohlc run reads, and run setup's, sweep setup's and the hold-out form's Seconds or Minutes is sent as `hybrid` where the range holds both ([dashboard](../../plans/next/dashboard.md) §5, §13), and `GET /api/v1/market/bars?source=candles` answers a past day's bars from the candle files (PRJ-26).

## 6. Tests

In `tests/unit/core/candles/` (the routes' in `tests/integration/app/`):

- **Fixtures from the writers themselves.** `tests/fixtures/candles/` is generated by `tools/fyers`' own encoders (`candles.encode` at versions 1 and 2, `chainfile.encode_chain`, `groups.path`), the code that writes the files on `beonedge`, so the fixtures carry the real files' bytes without copying FYERS data to `falcon`. Every frame decodes, and the counts, first and last stamps and flag tallies match the Python decoder's manifest. Hand-built malformed copies serve only the refusal tests.
- **Refusals:** each of §3's refusals, whole-file and per-frame, has a test seen failing first, naming the file and the frame.
- **Unknown stays unknown:** a value whose flag is off is `None`, for every price, volume, open interest, IV and Greek; a version 1 file's Greeks are `None`.
- **Look-ahead:** the replay at 09:15:59 holds no 09:15 candle, and at 09:16:00 it does; at second *t* no candle closing after *t* is served by any route.
- **The calendar:** a `.partial`, a misnamed file and a file under another year are skipped and counted; a spot-only day is listed with no chain.
- **Gaps:** a missing minute stays missing in the replay's grid and series, and a full day has no gap.
- **For C1's `ohlc` run:** the path day's frames, stamps, sides and sizes, FYERS IV and minute rows, as [simulator](../../engine/next/simulator.md) §11 lists them.
- **For C1's later part:** across days, a range spanning several daily files returns their candles in order, with none lost or repeated at a day boundary; the same option in a candle file and a chain file has one key (SID-8): both days open as `DayColumns`, and the view spells each contract's key from the day's own axis (`view.rs`, `instrument::of_day`); the key's own tests are in `tests/unit/core/instrument/`, and the candle root's scan in `tests/unit/core/scan/candles.rs`.

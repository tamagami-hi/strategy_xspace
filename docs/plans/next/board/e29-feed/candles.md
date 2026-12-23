# E29, part 2: the candles

T1 to T5 of [the plan](README.md). [data.md](data.md) says which file holds which key.

## T1: the candle files reach the API

**The setting.** `config.rs`: `candles: Option<PathBuf>` from `SSP_CANDLES_DIR`. It is **optional**: unset, every candle request answers `422 unconfigured "no candle data"`, as today, and `status` is not affected.

**The type.** `ssp-core/src/feed/candle_files.rs`, new: `CandleFiles { root: PathBuf }`. `FeedState` holds `candles: Option<Arc<CandleFiles>>`. `ssp_core::feed::Feed` is **not** changed: `ssp-app` builds it too, and it needs nothing here.

**`/health`.** `candles` stays a word: `"ok"` when the root's `1MIN` folder can be listed, `"unreadable"` when the setting names a folder that cannot, `"unconfigured"` when it is unset.

**`check.rs`.** `--candles <dir>`, optional, beside `--cache`.

**The container** (`release_manager/stacks/strategy_space/compose.strategy_space.yml`, service `feed`):

- `SSP_CANDLES_DIR: /data/candles`;
- the bind `ssp-app` has: `${SSP_CANDLES_ROOT}` at `/data/candles`, `read_only: true`, `create_host_path: false`.

**The deploy's check** (`release_manager/stacks/_shared/_ssp_candles.sh`) refuses this today: "only the app may mount the candle root". Change `SSP_CANDLES_GATE` so that **exactly `app` and `feed`** mount it, each once, each read-only, each with `SSP_CANDLES_DIR` naming it, and any other service still refused. Its comments, its `ok` line, the compose file's comment ("The app alone reads them") and `release_manager/README.md`'s paragraph on `candles_root` say the same. The files are readable by "other" (folders 775, files 664), so uid 10001 reads them as `ssp-app` does.

**Tests first.** `tests/unit/feed/config.rs`: the setting read, and unset is not a missing one. `tests/unit/feed/http.rs`: the three words of `/health`. `tests/unit/feed/check.rs`: the flag. `tests/release/live_candles.sh`: the feed mounts it once, read-only; the gate refuses a third service, a writable feed mount, and a feed whose setting names another folder. Its checks named "the app alone" are changed on purpose; say so in the body.

## T2: one day's 1-minute candles

In `ssp-core/src/feed/candle_files.rs`:

```rust
pub struct Minute { pub start_ms: u64, pub instrument: usize, pub cell: Cell }
pub struct DayMinutes { pub rows: Vec<Minute>, pub refused_frames: u64 }

impl CandleFiles {
    pub fn minutes(&self, keys: &[InstrumentKey], date: Date) -> Result<DayMinutes, FeedError>;
}
```

`rows` is ordered by `(start_ms, instrument)`; `instrument` is the key's place in `keys`; `Cell` is `ssp-core/src/candles/frame.rs`'s, whose getters already answer `None` for a value whose flag is off.

| Key's kind | File under `1MIN/` | The row |
| --- | --- | --- |
| `IDX` | `INDEX/<venue>/<folder_name(name)>` | its one instrument |
| `EQ` | `equity_place(venue, date)` | `equity_symbol(venue, name)`; the BSE has no such folder, so no rows |
| `FUT`, `SFUT` | `FUTURES/<venue>/<folder_name(name)>` | kind `future` with the key's expiry |
| `OPT`, `SOPT` | `CHAIN/<venue>/<folder_name(name)>` | the header's expiry equals the key's, then the strike's place on the axis, and the side |

- **`<venue>` is the key's own** (`key.venue()`): no fallback from one exchange to the other.
- **Group the keys by file** and open each file once, one after another, so one decoded file is held at a time.
- **Use the readers there are:** `read_candles` with `Rows::Symbols` for `INDEX` and `EQUITY` (it streams and keeps only those rows), `Rows::All` for `FUTURES`; for a chain `chain_header` first, and `read_chain` only when some key has that expiry.
- **Addresses:** `parse_address` as now. `Origin::of` is for the archive and is not called, so an `SOPT` key is fine here.
- **No file that day:** no rows. **A file that does not list the key:** no rows.
- **A file that is refused** (a bad checksum, a torn tail, a header that disagrees with its path): a new `FeedError::SourceRefused(String)`, `422 source_refused`, naming the file below the root, its day and the reason. The day is never skipped in silence; a caller asks for the days either side.
- **Frames refused inside a good file** are left out and counted in `refused_frames`.

**Tests first.** `tests/unit/core/feed/candle_files.rs`, over `tests/fixtures/candles/OHLC`, and `SIDS`, which holds `M&M`'s and `INFY`'s option chains and `INFY`'s future on the BSE:

- each kind's minutes equal the manifest's or the same day read directly by the existing reader; a SENSEX option and future on the BSE; an `M&M` option;
- a volume, open interest or IV whose flag is off is `None`, never 0;
- an option whose expiry is not that day's gives no rows, and its chain file's frames are not decoded (count opens as `candles/read.rs`' tests do);
- 100 `EQ` keys open the day's file once;
- `SFUT:BFO:…` never opens an NSE file;
- each of three broken files answers `source_refused` naming it.

Control: match a future by its place in the header instead of its expiry.

## T3: the route

`routes_candles.rs`. `source` absent or `candles` reads the files; `derived` stays as it is but for its paging.

| | |
| --- | --- |
| **Request** | `key` (1 to 100; `derived` keeps 20), `timeframe`, `from`, `to`, `source?`, `greeks?=1`, `format?`, `cursor?`. `origin` beside the files is `400 bad_request` ("origin chooses among archived seconds") |
| **Which candles** | those whose close is in `(from, to]` |
| **Row** | `ts_open`, `key`, `ts_close`, `open_paise`, `high_paise`, `low_paise`, `close_paise`, `volume?`, `oi?`, `gapped`, `partial`, and with `greeks=1` `iv?`, `delta?`, `gamma?`, `theta?`, `vega?` |
| **Order** | by `ts_open`, then by the key's place in the request |
| **Page ends** | at 12 MiB of held rows or the format's row limit, or at the end of the first day finished after 60 seconds |
| **`meta`** | `source: "candles"`, `origin: null`, `truncated_at: null \| "limit" \| "time"`, `next_cursor`, `refused_frames` |
| **CSV, Arrow** | the same rows; headers `x-next-cursor`, and `x-refused-frames` when it is not 0 |
| **Errors** | as today, and `422 source_refused` |

- **A 1-minute candle** has `ts_close` = `ts_open` + 60,000, `gapped` 0, `partial` 0.
- **`iv` is a fraction** (0.1342, the file's percent divided by 100), as `chain` answers it. IV and the Greeks are FYERS' own; nothing is computed here, so where FYERS gave none they are absent. They need a floating cell: `Cell::Float(f64)` and `ColumnKind::Float` in `format.rs`, Arrow `Float64`. Prices stay whole paise.
- **Until T4,** a timeframe other than `1m` from the files answers `422 unconfigured`, naming the timeframe.
- **No span limit for the files:** the page bounds the work. `derived` keeps its limits, since a day of seconds is heavy.

**Paging, for both sources.** Today the whole range is built and then cut at a row count. Instead, `ssp-core/src/feed/candle_pages.rs`, new, walks the days in order, builds one day's rows for all keys, sorts them, drops those at or before the cursor, and stops when the page is full or late. The cursor is `Position`'s text, `<ts_open>-<instrument>`, as `seconds` uses.

- A page resumes at the cursor's day, so no earlier day is read again.
- **A page may hold no rows and still have a cursor,** when a minute passed over days that hold nothing for these keys. Its cursor is then the last day's end with `usize::MAX`, as `whole_seconds` writes one. A client loops until `next_cursor` is null.
- `Reading` keeps "the client left". The 15 minutes (`LimitSettings.read_limit`) become `page_time`, 60 seconds, and pass to the walk as "is it late", asked after each day.

**Why 60 seconds:** Cloudflare gives up on an answer that has not begun after 125 seconds. A request may wait 10 s for its turn, reads for 60 s, finishes its day and builds its answer.

**Why at most 100 keys:** an option's key is about 41 characters in a URL, so 100 are about 4 KB, and nginx refuses a request line over 8 KB.

**Memory.** One decoded file is at most about 7.3 MiB, then come the page's rows and the body built from them.

- Count a row at its real size, as `Row::held_bytes` does. Today's 160 bytes a bar leaves out the key's text and the cells, and a row with the Greeks has six more cells, so its pages are shorter.
- `held.rs`: a files request weighs 32 MiB, so two run at once in the 64 MiB pool. `derived` keeps its weights. `Shape` reads `source`. If the memory test below does not hold, raise the weight, never the ceiling.

**Caching.** Candle files are rewritten, so an answer from them carries `Cache-Control: no-store` and no `ETag`, and `tagged` must not answer `304` for one: it decides from the path and `source` before the read. The same holds for T8's chain.

**Tests first.** `tests/unit/feed/routes_candles.rs` and `tests/unit/core/feed/candle_pages.rs`:

- no `source` answers the fixture's candles: the test that shows today's `422`;
- the pages joined equal the whole answer, for both sources, at page sizes of 1 row, a day less one row, a day, and more; each day's file is opened once per page that touches it, and no earlier one;
- `to` = 10:00:00 gives the candle that closed at 10:00 and not the next (rule 6);
- with `page_time` zero a page ends after its first day with `truncated_at: "time"`, and the pages still join to the whole. This replaces `span_too_large` for a slow read (`tests/unit/feed/routes_candles.rs`' last test, changed on purpose);
- a range with nothing in it ends with a null cursor;
- JSON, CSV and Arrow hold the same values, a missing one null;
- `If-None-Match` never gives `304` from the files, and still does for `derived`;
- 101 keys, `origin` beside the files, and an unknown source are refused.

`tests/integration/feed_memory`: the server under 160 MiB with two requests at once for a chain day and for 100 stocks of a made-up 3,000-stock day.

## T4: longer bars, from the minutes

`3m`, `5m`, `10m`, `15m`, `30m`, `60m` and `1d`, by BAR-8's rule: built from the 1-minute file, aligned to 09:15 IST.

- **Use what a run uses:** `candles::built::merged` for the bar and `candles::path_day::FrameGrid` for the grid. Open is the first minute's, high and low the extremes, close the last minute's, volume the sum when every minute's is known (absent otherwise), open interest and the Greeks the last minute's.
- **`gapped`** is 60 for each minute of the bar with no candle of that key. For an option that usually means it did not trade; the file cannot tell a quiet minute from a lost one, and the manual says so.
- **`partial`** is 1 when the F&O session's close cuts the last bar, whose `ts_close` is then the close. For futures and options only. For an index or a stock, or with no session row in force that day (the NSE's seeded rows start on 2024-10-01), it is absent and `ts_close` is the bar's full end: later than the truth is safe, earlier would be looking ahead.
- **No minute is dropped,** whatever the session's close.

**`1d`:**

- `ts_open` is the day's 00:00 IST and `ts_close` the next 00:00 IST. A day's candle is known only when the day is over, and the exchange's own close is worked out after trading ends.
- It is built from the day's minutes from 09:15 on, and carries `built: 1`. `gapped` and `partial` are absent.
- `derived` day bars stay as they are.

**Tests first.** The 5-minute and 60-minute bars equal `built_bars`' for the same chain day; a missing minute shows in `gapped` and changes no other bar; a volume with one unknown minute is absent; the last 60-minute bar of an F&O day is short and says so, an index's is not marked; `to` at 15:30 gives no day candle of that day, and at the next midnight it does.

## T5: day candles from the year files

**Allowed by the operator** (ENG-15, 2026-12-23), for this file and the six helpers below and nothing else in the engine. Until this task lands, `1d` is T4's.

`ssp-core/src/candles/year.rs`, new: `read_year(root, &YearPlace, rows) -> Result<YearCandles, CandleFileError>`, for `1DAY/INDEX/<exchange>/<name>/<year>.bin.zst` and `1DAY/EQUITY/NSE/<year>.bin.zst`.

- **The format** is BAR-5's `candles` schema with two differences ([fyers-historical-data](../../../../market_data/reference/fyers-historical-data.md), "The day files"): the timeframe is `1DAY`, and the period is the year (`2026`), which `parse_candle_header` cannot read since it expects a day.
- **Reuse:** `open_header`, `decode_candles` and `Rows` as they are. Six private helpers of `candles/header.rs` (`instrument`, `check`, `finished`, `text`, `date`, `field`) become `pub(super)`. `read.rs` is not touched: its walk refuses any stamp off the file's one day, so `year.rs` has a short loop of its own over `Framer`. **No body of an existing function changes.** If one has to, stop and put it in the report.
- **Refused:** the whole file as a day file is, and one whose year is not its name's. **One frame:** a stamp not at 00:00 IST, off the year, or not after the last.

**Which day comes from where:**

1. The year file has a frame for the date, and the key's candle in it: that candle, `built: 0`.
2. It has the frame, and the key has none: the stock did not trade. No row, and the minutes are not opened.
3. It has no frame for the date (today, every day after 2026-12-02): T4's candle from the minutes, `built: 1`.

`meta.day_files` lists the year files' own `source` texts (`fyers 1D`, `fyers 1D+1MIN`). A file marked with both holds some days built from minutes and does not say which, and the manual repeats that.

Futures and options have no day files, so theirs are always built.

**The deploy's check:** `ssp_candle_modes` walks `1DAY` as it walks `1MIN`, when the folder exists.

**Tests first.** `tests/unit/core/candles/year.rs`, over a new fixture year of an index and of three stocks, written by `tools/fyers`' own writer: values equal its manifest; each refusal; a stock with no candle on a day; the three rules above; a range over two years in order, none lost or twice. Then the whole of `ssp-core`'s candle and backtest tests, untouched and green.

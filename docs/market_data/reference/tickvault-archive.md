# What tickvault writes

**A summary for this project's reader, not the authority.** The authority is tickvault's own specification: `~/PROJECTS/market_data_dwndr/docs/20-data-and-storage/bin-structure-spec.md` (locked) and `backend/app/bin_codec/layout.py` (the code that writes it). Where this page and they differ, they win and this page is corrected (RULES.md, Preparing context 4). Read on 2026-10-28 at `market_data_dwndr` `5f62a2f`, checked again against `layout.py`, `writer.py`, `reader.py` and `scan.py` on 2026-10-29, and against those and `compress.py` on 2026-10-30 at the same commit (A1), when every index chain file in the archive was decoded and compared with tickvault's own `scan_frames` ([A1's check](../reports/2026-10-30/a1-decode.md)); the VPS ran `market-data-dwndr-backend:0.2.1`. The matrix files were checked against the same files on 2026-10-31 (B1), when every file of the archive, the matrices among them, was decoded and compared with `scan_frames` ([B1's check](../reports/2026-10-31/b1-decode.md)).

## Where the files are

`/srv/data/DATA_DOWNLOADER/ARCHIVE/` on `beonedge`, owned by uid 10001, files mode 0600:

```
INDICES/<UNDERLYING>/<YYYY-MM-DD>.bin.zst   option chain, one underlying (NIFTY, BANKNIFTY, FINNIFTY,
                                            MIDCPNIFTY, SENSEX, BANKEX), L1, 1 Hz
STOCKS/<YYYY-MM-DD>.bin.zst                 every F&O stock: spot + 3 futures, L5, 1 Hz, as a matrix
INDICES_FnO/<YYYY-MM-DD>.bin.zst            every index: spot + 3 futures, L5, 1 Hz, as a matrix
```

A day may also have **axis segments**, `<date>.p2.bin.zst` and on, in the same folder (below). Dotfiles are interrupted writes and are never read. The raw `.bin` exists only during the session under tickvault's live `MARKET_DATA/`; at the close it is compressed whole with **zstd level 17** into the archive and the raw file is removed once the archive is verified.

**A day can leave the archive only by the operator's hand** (rule 4's one exception): SRC-9 moved 2026-11-24's files, a holiday tickvault was not told of, to `/srv/backup/holiday-2026-11-24/` on 2026-11-26. A scanned day that leaves keeps its scan record and needs no step: since E9 there is no registry, so no rebuild check and no withdrawn list (D74's, [security-id-plan](../completed/security-id/security-id-plan.md) §3); [instrument-keys-plan](../next/instrument-keys-plan.md) §3 and [containers-and-deployment](../../manual/containers-and-deployment.md) say how the scan records are kept.

## Framing (every file)

```
file  := header_frame  data_frame*
frame := u32 payload_len (LE)   payload[payload_len]
```

The first payload is the header (tag `u32 0`), every later one a data frame (tag `u32 1`), one per captured second. All integers are little-endian. A `String` is a `u64` byte length and UTF-8 bytes; a `Vec<T>` is a `u64` count and the elements. **Prices are `i64` paise** (₹24,567.05 is `2456705`; India VIX 12.34 is `1234`); quantities, open interest, volume, tokens, timestamps and sequences are `u64`; depth order counts are `u32`. The only float is the header's `f64` risk-free rate.

## Index option chain (`INDICES/…`), schema 2

**Header:** `tag`, `schema_version = 2`, `trading_date`, `underlying`, `expiry_date` (one expiry per file), `risk_free_rate`. The expiry is the nearest on or after the trading date (tickvault's `find_nearest_expiry`, `backend/app/chain/assembler.py`: `e >= today`), so on an expiry day the file holds the expiring chain, and DTE 0 exists in the archive.

**Frame:** `tag`, `timestamp_unix_ms`, `sequence`, `spot_price` (paise), `vix` (×100), then `calls` (15 vectors), `strikes` (`Vec<i64>`, paise, strictly ascending), `puts` (15 vectors). All 31 vectors have the frame's own length *N* (at most 101, ATM ± 50), and **position *i* of every vector is the strike `strikes[i]`**. *N* and the strikes may change from one frame to the next within a file.

**The 15 columns per side, in order:** `ltp` i64, `oi` u64, `volume` u64, `buy_quantity` u64, `sell_quantity` u64, `bid` i64, `bid_qty` u64, `ask` i64, `ask_qty` u64, `oi_day_high` u64, `oi_day_low` u64, `ohlc_open` i64, `ohlc_high` i64, `ohlc_low` i64, `ohlc_close` i64.

**Schema 1** (older files) carries the strike axis in the header and none in the frames. **Header:** `tag`, `schema_version = 1`, `trading_date`, `underlying`, `expiry_date`, `risk_free_rate`, then `strikes` (`Vec<i64>`, paise). **Frame:** as schema 2 without `strikes`: `calls` (15 vectors) then `puts` (15 vectors), each of the header axis's length by intent. tickvault's readers accept v1 and its writers never produce it (`layout.py`, `SCHEMA_VERSION_HEADER_AXIS`); its reader attaches the header axis to every frame **without checking the vectors' length** (`reader.py`, `IndexReader.frame`). A schema change never shares a file: tickvault's `resolve_index_segment_path` continues a v2 run that meets a v1 file in a new `.pN` segment. In this archive no day holds both: its schema 2 arrived in commit `f30d2bd` on 2026-08-31 at 18:47 IST, after that day's close, and the two `.p2` files of that day (NIFTY and FINNIFTY) are schema-1 segments rolled at a width change near 12:00 IST (A1's check).

**This project's reading of schema 1 (row 28, conservative):** every index chain day with a v1 segment is **`axis_untrusted`**: listed, left out of runs by default, and never used silently. The reader refuses any v1 frame whose 30 vectors agree with each other but differ in length from the header axis (`header_axis_mismatch`), counting it, and never decodes it against that axis; tickvault's own reader attaches the header axis to such a frame regardless. Same-width damage cannot be detected from the file (below), which is why a whole v1 day, not just its refused frames, is untrusted. Which days are v1 is read from each file's header by the first archive scan (build order A1) and recorded in each source-day's scan record since E9 (`source_days`' `schema_version` and `axis_untrusted`; the registry's day records before); from the archive's first day, 2026-07-23 (2026-08-10 for MIDCPNIFTY and BANKEX), through 2026-08-31: 144 days, all of them schema 1 whole (A1's check, 2026-10-30). Rebuilding the true axes offline, from `_instruments/<date>/NFO.csv` and the `sequence` resets that mark each restart, is possible later and not planned.

**Not stored:** IV and the Greeks (tickvault recomputes them from the header's risk-free rate; this project never uses that rate: Greeks use the admin's repo rate, the engine's ENG-8), `change`, `change_in_oi`. **No instrument tokens and no lot sizes** are in an index file: an option is known only as (underlying, expiry, strike, CE or PE).

## Matrix files (`STOCKS/…` schema 1, `INDICES_FnO/…` schema 1)

**Header (stocks):** `tag`, `schema_version`, `trading_date`, `risk_free_rate`, then `Vec<StockRef>`: `tradingsymbol` (verbatim, e.g. `M&M`), `name`, `spot_token` u64, `lot_size` u32, and `Vec<FutureRef>` (1 to 3, ordered current, mid, far): `token` u64, `expiry` String, `lot_size` u32.

**Header (index F&O):** the same shape with `Vec<IndexFnoRef>`: `underlying`, `spot_symbol`, `spot_token`, `futures`.

**Frame:** `tag`, `timestamp_unix_ms`, `sequence`, then four legs, `spot`, `fut_current`, `fut_mid`, `fut_far`, each an `InstrColumns` across all *N* rows in header order:

- eleven scalar vectors: `ltp` i64, `oi` u64 (0 for spot), `volume`, `buy_quantity`, `sell_quantity`, `oi_day_high`, `oi_day_low` (u64), `ohlc_open`, `ohlc_high`, `ohlc_low`, `ohlc_close` (i64);
- `depth`: a `Vec<DepthLevel>`, so on the wire a `u64` level count (5 as tickvault writes it, `DEPTH_LEVELS`) and then the levels, best first, each six vectors: `bid_price` i64, `bid_qty` u64, `bid_orders` u32, `ask_price` i64, `ask_qty` u64, `ask_orders` u32 (`writer.py`, `reader.py` `_decode_instr_columns`). A reader that skips the count misreads every matrix frame.

A row with fewer than three futures has **undefined values** in its unused `fut_*` slots; whether a slot is valid comes from the header's `futures.len()`. A price of `0` means no data. tickvault's writer zeroes a new board's slots (`InstrColumns.zeros`) but checks nothing of their values, and a header row lists 1 to 3 futures: an index with none is left off the index F&O board (`index_fno/board.py`), and a stock is on the board only for its futures.

**Prices of `0`.** tickvault writes `0` for a price it has no data for. **This project reads every price field equal to `0` as unknown** (`ltp`, `bid`, `ask`, `ohlc_*`, `spot_price`, `vix`, the depth prices), in every file kind; a quantity, a volume or an open interest of `0` stays a value (RULES.md rule 5).

**Axis segments.** The header fixes the rows. When tickvault's board changes width mid-day it rolls to a new segment (`<date>.p2.bin`) with its own header rather than appending frames of another width; an oscillating board reuses the segment that already matches. **A day is the union of its segments**, ordered by timestamp, each frame decoded against its own segment's header.

## Order, duplicates and torn records

- **Frames are mostly in time order, not always.** tickvault's own reader stable-sorts a file's frames by `timestamp_unix_ms` (`reader.py`, `_scan`), and `sequence` resets to 0 whenever tickvault restarts (`scan.py`), so `sequence` proves continuity only within one run and is never an order.
- **This project's one rule,** in `ssp-core::archive`, used by the replay store, the simulator and the market data API alike (archived days and today's live files): the frames of a day's segments are merged and **stably sorted by `timestamp_unix_ms`**; a frame's second is its timestamp floored to the second in IST; **within one second, the last frame in that order is kept** and the others are counted as duplicates; `sequence` is kept as information only. The live tailer serves a second only once it is closed (the market data API's §5), so the live and archived readings of a day agree frame for frame. Made exact in A1 (`archive::order`):
  - **refused frames are not frames:** the rule runs over valid frames only, so a second whose only frame is refused is a gap, and a refused frame never displaces a valid one in its second;
  - **segments are concatenated in number order,** the base file first, then `.p2`, `.p3` and on (tickvault's `segment_paths` sorts names, which differs only from `.p10` on; index days have at most a `.p2`), each in file order, and only then sorted, so at an equal millisecond the later frame in that order wins, within a file and across segments;
  - the kept frame keeps its own `timestamp_unix_ms` and `sequence`.
- **A torn last record** (a length prefix without its whole payload) is reported and not read, as tickvault's `scan_frames` does; it is never padded.
- **Each file's counts follow `scan_frames`,** so they can be compared with tickvault's: `data_frames` counts the complete records of at least 12 bytes whose tag is 1, refused ones included; the first and last timestamps are those records' first and last in file order; a torn tail is reported exactly when `scan_frames` sets `truncated`. `sequence_resets` counts the valid frames whose `sequence` is not above the previous valid frame's, in file order: where tickvault restarted.

## Fixtures for this project's tests

Generated **once, offline**, by `tests/fixtures/generate.py` (A1), which runs in a throwaway uv environment pinned to tickvault's own versions and imports tickvault's `bin_codec` from its repository, never writing to it:

```bash
uv run --no-project --python 3.13 --with numpy==2.5.1 --with zstandard==0.25.0 \
  python tests/fixtures/generate.py --tickvault /home/nethunter07/PROJECTS/market_data_dwndr
```

- **Schema 2** through tickvault's `writer.IndexBinWriter` (one open, bind, flush, append and close cycle per capture generation), the header through `encode_index_header`, and `.p2` names through `writer.resolve_index_segment_path`.
- **Schema 1** through a port of tickvault's own v1 test builder (`_write_v1_file` in `backend/tests/test_index_frame_axis.py`), which its writer cannot produce.
- **The broken copies** through a port of `writer.encode_index_frame` without its `validate()` call, checked byte-equal to the real encoder on a valid frame.
- **Every file** compressed by `compress.compress_file` (level 17, one thread, no content size), then read back with tickvault's `reader.IndexBinReader` and `scan.scan_frames`.

`tests/fixtures/manifest.json` records tickvault's commit, the versions and the command, each frame's verdict annotated by hand, what `scan_frames` and tickvault's reader returned, and every day's expected frames. The bytes are committed (`.gitignore` excepts `tests/fixtures/**/*.bin.zst`), so CI reads only them and never needs `market_data_dwndr`; running the script again must not change them. **`tests/fixtures/archive/` gains no file after A2,** whose golden registry was its rebuild until E9 (its keys are now `tests/fixtures/keys/`): a day added later gets a root of its own beside it. A3 added a BSE chain this way (`f24d42a`), SENSEX's 2026-10-29 in `tests/fixtures/sensex/`, through `IndexBinWriter` like the other schema-2 days, its frames listing their `spot_base` in the manifest ([security-id-plan](../completed/security-id/security-id-plan.md) §3, "The golden registries", retired in E9). B1 added the matrix files this way (`6752fe4`): `tests/fixtures/matrix/` holds STOCKS 2026-10-29, written by `StockBinWriter` in three capture generations (three stocks into the base file, four into the `.p2` that `resolve_segment_path` rolls for the new width, three again appended behind a sequence reset), and INDICES_FnO 2026-10-29 by `IndexFnoBinWriter`. Every value follows a scheme the manifest's `matrix` key states, unused future slots hold scheme values that only the header marks undefined, and tickvault's `StockBinReader` and `IndexFnoBinReader` read every value back as written. `tests/fixtures/matrix_broken/<case>/` holds 16 broken copies, the frame faults through a port of `encode_stock_frame` without `validate()`, checked byte-equal to tickvault's on a valid frame. B3 (`6b6b4a4`) recorded each matrix row as tickvault's readers read it back, its symbol, spot token, a stock's lot size and each future's token, expiry and lot size (`tickvault_reader.refs`), and added `tests/fixtures/matrix_names/<case>/`: three valid days written the same way whose rows registration (the scan since E9) cannot key as they stand (an `INDICES_FnO` row naming the unclassified NIFTYNXT50, one naming "NIFTY 50", a `STOCKS` tradingsymbol "M:M"), under the manifest's key `matrix_names`.

## Sizes (2026-10-28, raw)

NIFTY or SENSEX about 585 MB a day (≈ 23,100 frames of about 25.3 KB), INDICES_FnO 191 MB, STOCKS 5.83 GB (about 0.26 MB a frame). Compression is 14–27×. Measured in [the 2026-10-28 survey](../reports/2026-10-28/archive-survey.md).

## What tickvault learned the hard way

- **v1's header-level strike axis mis-labelled whole days, in two ways** (tickvault's `bin-structure-spec.md`, `plans/tickvault-data-loss-root-cause-and-remediation-plan.md`, `plans/one-file-axis-storage-design.md` §9):
  - **Width changes.** A restart could change the ATM ± 50 window's count, and the frames written after it were narrower than the header's axis yet judged against it: 8 of the 15 NIFTY sessions tickvault measured from 2026-08-11 to 2026-08-28 (08-12, 08-13, 08-14, 08-17, 08-18, 08-26, 08-27, 08-28), about 128,110 frames, 99.98% of 08-26 and 08-27. Detectable, by comparing each frame's vector length with the header axis.
  - **Same-width slides.** A restart could keep the count and change which strikes it covered. On 2026-08-31 BANKNIFTY kept width 101 all day while the window slid inside the listed strikes. Not detectable from the file, and not recoverable from the archive alone. NIFTY (99.95%) and FINNIFTY (52%) were mis-mapped the same day too, but by width: A1's reader refuses exactly those shares of their base files (9,472 of 9,477 frames and 4,938 of 9,477).
  - v2 puts the axis in every frame. This project's reader takes each v2 frame's own axis, never reuses one frame's axis for another (RULES.md, rule 5), and treats v1 days as above.
- **Equal counts never imply equal axes.** The same check applies to the matrix files: a frame whose vectors do not match its header's row count is refused, never padded. A restart that kept the row count but changed which instruments the rows are would append behind the old header, since `resolve_segment_path` compares counts only, and the file could not show it. tickvault rebuilds a restarted board from that day's archived instrument snapshot (`kite/instruments.py`, `InstrumentStore.get` without `refresh`, called by `capture/bootstrap.py`), so a restart on the same day lists the same rows in the same order. A restart appended behind a header shows as a sequence reset: on 2026-10-31 the archive held 62 in 22 of the 69 STOCKS files and 53 in 16 of the 57 INDICES_FnO files ([B1's check](../reports/2026-10-31/b1-decode.md)).

## What this project's reader refuses

`ssp-core::archive` (A1) checks every record of an index chain file and refuses what fails, never repairing it (RULES.md rule 5). A refused frame is counted once, under its first fault, is never decoded against any axis and never enters the day; the file's other frames are read.

- **A record after the header** is judged first by its tag: one shorter than its 4-byte tag is `short_payload`, a tag other than 0 or 1 is `unknown_tag`, and a second header (tag 0) is `unexpected_header`.
- **A data frame (tag 1)** is checked in this order, and refused at the first fault:
  1. its shape: `short_payload` (the payload ends before a field, or before the elements a vector's count declares; a count is checked against the bytes left before anything is read or allocated), `vector_length_mismatch` (its 31 vectors, or a schema-1 frame's 30, are not all one length), `trailing_bytes` (bytes after the last vector);
  2. its axis. For schema 2, the frame's own strikes: `axis_empty`, `axis_too_wide` (more than 101, tickvault's `MAX_STRIKES_PER_FRAME`), `axis_not_positive` (the first strike is not above 0) and `axis_not_ascending` (duplicates included), which are exactly what tickvault's `IndexFrame.validate()` refuses to write, so a frame failing one did not leave its writer intact. For schema 1, `header_axis_mismatch` (row 28);
  3. its date: `off_date`, a timestamp whose IST date is not the header's `trading_date`, so a stray timestamp never stretches the day's grid (REP-2).
- **A file** is refused whole and contributes nothing when it is `read` (it cannot be opened or decompressed; a cut zstd stream fails as "incomplete frame", which is a read error and never a torn tail), `no_header` (empty, or its first record is not a header), `unknown_schema` (neither 1 nor 2), `bad_header` (a string, a date or the rate does not parse, or bytes follow it), `bad_header_axis` (a schema-1 axis that fails the axis checks above) or `header_mismatch` (its `trading_date` or `underlying` differs from its path, `INDICES/<UNDERLYING>/<date>…`).
- **A day** is refused whole, never served in part, when any of its files is refused, or when its segments' headers disagree on the trading date, the underlying or the expiry (`segments_disagree`; the path check already holds the first two to the folder and the name, so in practice it is the expiry).
- **A day with any schema-1 segment is `axis_untrusted`, all of it,** row 28's reading, so a day that mixed the schemas would be untrusted whole too (the archive has none). The flag travels with the day.
- **A torn last record** is reported with its offset, its declared length and the bytes present, and is never read or padded. It is not a refusal.
- **A price of 0 is unknown at the reader:** the accessors of the 7 price columns, spot and VIX answer nothing for 0, while the 8 quantity columns answer their exact value, 0 included.

**The matrix files** (`STOCKS/…` and `INDICES_FnO/…`, B1) are checked the same way, against their header's rows (`ssp-core::archive::matrix`):

- **A record after the header** is judged first by its tag, as above.
- **A data frame** is refused at its first fault, in wire order: `short_payload`; `depth_levels`, a leg whose depth count is not 5 (tickvault's writer always writes `DEPTH_LEVELS`, and the rest of the frame cannot be laid out without it); `vector_length_mismatch` (its 4 × 41 vectors are not all one length); `trailing_bytes`; then `header_axis_mismatch`, when they agree with each other but not with the header's row count; then `off_date`.
- **A file** is refused whole when it is `read`, `no_header`, `unknown_schema` (any schema but 1), `bad_header` (a string, a date or the rate does not parse, a row lists more than three futures, a future's expiry is not a date, or bytes follow the header) or `header_mismatch` (its `trading_date` differs from its name). A header of no rows is read: its frames hold nothing.
- **A day** is the union of its files, base first and then `.p2` and on, each frame checked and read against its own segment's header, merged by the one timestamp rule above. A refused file refuses its day. Nothing else must agree between the segments, whose rows differ by design.
- **Unknown stays unknown:** a price of 0 (the scalar prices and the depth prices) is unknown; a quantity, an open interest or an order count of 0 is 0; and every value of a future slot beyond its row's futures is unknown, whatever bytes it holds.

# Instrument keys: a plan

**Status:** built in E9 (SID-8 to SID-10, REL-5), from the board's [e9-keys](../../plans/next/board/e9-keys/README.md) plan, T1 `926ffb3f` to T10 `487116b0`, with T13 `d6ded8fb`; written from the code as built. It replaces the [security-id plan](../completed/security-id/security-id-plan.md), whose registry the code no longer has. It moves to `completed/` at E9's close.

An instrument's **key** is its identity everywhere: a packed fixed-width value in memory, and text in stored files, the API, the feed and the dashboard (SID-8). Each day numbers its own contracts where it needs numbers. No process holds a global key table, and nothing assigns ids.

## 1. The key

`InstrumentKey` (`crates/ssp-core/src/instrument/key.rs`) derives `Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash`, and its fields come in this order, so the derived `Ord` is the sort everywhere:

| field | type | none |
|---|---|---|
| `kind` | `Kind`: `Idx`, `Eq`, `Fut`, `Opt`, `Sfut`, `Sopt`, in that order | |
| `exchange` | `Exchange`: `Nse`, `Bse`, `Nfo`, `Bfo` | |
| `name` | `Symbol` (`instrument/symbol.rs`): `[u8; 15]`, zero-padded, so a shorter name sorts first, as text does | |
| `expiry` | `u16`, days since 1970-01-01 | 0 |
| `strike_paise` | `u32` | 0 |
| `side` | `OptionSide`: `None`, `Ce`, `Pe` | `None` |

- **Its size** is at most 24 bytes, and `Symbol` is 15: `an_instrument_key_is_at_most_24_bytes` pins both.
- **The kind names what it is** (SID-9). `IDX` is an index, India VIX included (`IDX:NSE:INDIAVIX`); `EQ` a stock; `FUT` and `OPT` an index's future and option; `SFUT` and `SOPT` a stock's. A key reads the same without the exchange classifier.
- **A symbol** (SID-10) is any non-empty UTF-8 of at most 15 bytes without `:` or NUL, so a stock's tradingsymbol is spelled verbatim, `&` and `-` included. Over 15 bytes is `key_out_of_range`; empty, `:` or NUL is `key_malformed`.
- **The text form** (`instrument/text.rs`): `InstrumentKey::parse(&str)` and `Display`, colon-separated, one field per part the kind has:

  ```
  IDX:NSE:NIFTY
  IDX:NSE:INDIAVIX
  EQ:NSE:M&M
  FUT:NFO:NIFTY:2026-11-27
  OPT:NFO:NIFTY:2026-11-03:2420000:CE
  SFUT:BFO:<symbol>:<expiry>
  SOPT:NFO:M&M:2026-12-29:350000:CE
  ```

  `parse(display(k)) == k` for every key. A kind refuses the fields it does not have.
- **`KeyError`** (`instrument/error.rs`) has four codes:
  - `key_unknown_kind`: the text begins with none of the six prefixes;
  - `key_malformed`: a field is not written as a key writes it, naming the field. An all-digits text is `key_malformed` too, saying that a key, not a numeric id, is wanted; `parse` checks it before the kind, and the feed and the app use this rule alone;
  - `key_out_of_range`: a field outside what a key holds, naming it (a 16-byte name, an expiry past the `u16`, a strike past the `u32`);
  - `key_kind_mismatch`: the classifier holds an `OPT` or `FUT` symbol as no index, or an `SOPT` or `SFUT` symbol as one, naming the symbol and the kind given.
- **Where `key_kind_mismatch` is raised** (KQ2). Parsing is syntax only. The check is `InstrumentKey::check_kind`, called where a key meets the classifier: an API request (`ssp-app`'s `http/market_data.rs::key_named`, the feed's `feed/address.rs`), and a day's own key table (`instrument/of_day.rs`, where a matrix row that names no index is refused as an `FUT` or `IDX`).

## 2. A day numbers its own contracts

- **`DayKeys`** (`instrument/day_keys.rs`) is one source-day's ordered contract table, used where a day needs numbers: slot `i` is `keys[i]`, slot order is the axis order, and a repeated key is refused. It lives as long as the day it numbers. Inside a run, day columns are still addressed by frame, side and strike position; a contract's key is built from the day's own axis (`of_day.rs`: `option_key`, `future_key`, `spot_key`).
- **The quote guard is a key compare** (KQ6). A quote answers only when the view's key for the cell equals the key asked (`sim/quote.rs`); a quote whose key names another index is unknown even when its expiry, strike and side match.
- **`lot_disagreement`** (KQ9) compares a matrix leg's lot with **the day's own matrix header** lot for its key, not with a registry's attribute. A day with no header lot (an index chain day, a candle day) reports none.
- **Store v2** (`crates/ssp-core/src/store/`, the folder `v2`, `STORE_SCHEMA` 2):
  - each stored day has a `keys.bin` (magic `SSPKEYS`): its keys as text in slot order, each matrix key with its header lot (a flag and a `u32`), then the presence grid. It replaces `securities.bin`;
  - `grid.bin` (grid version 2) holds slots, not ids;
  - the manifest's `schema` is 2, and `grid.bin`, `ts_ms.col` and `keys.bin` are required;
  - a day whose segments give one key two lots is not transcoded;
  - the release before refuses a v2 day on four counts (its schema, its missing ids, its artifacts, its grid version), and this release refuses `keys.bin` version 1.

## 3. Scan records

- **The table** `source_days` (migration `0023_source_days.sql`): one row per source-day, `(date, source)` its primary key. `source` is the archive qualifier (`INDICES/NIFTY`, `INDICES_FnO`, `STOCKS`) or the candle source (`OHLC/1MIN/EQUITY/NSE`). `kind` is `archive_chain`, `archive_matrix` or `candle`; `state` is `accepted`, `refused` or `left_out`, with a `reason` exactly when it is not accepted. Beside them: `schema_version`, `frames`, `refused_frames`, `duplicates` and `axis_untrusted`, each null when not known (rule 5), `scanned_at`, and `holdings` (a JSON array, never on a chain day). The code is `crates/ssp-core/src/scan/` (`ScanKind`, `ScanState`, `ScanRecord`, `Holding`, `ScanIndex`) and `crates/ssp-app/src/db/source_days.rs`, which the feed includes. The feed's role `ssp_feed` may select it.
- **Two tiers** (KQ12):
  - **per-second source-days are scanned in full on arrival.** A chain day of an index the classifier has no row for is `left_out` (`unclassified`) and not decoded; a day whose axes fail to decode is `refused` with the error's text; otherwise it is `accepted` with its frame counts and lowest segment schema. A matrix day is `left_out` for an unclassified index row, `refused` for a row name no key holds (naming the row and the `KeyError` code), and otherwise `accepted` with its holdings;
  - **candle files are never opened to build the catalogue.** The candle root is listed by folder name, and its decisions come from names, the classifier and the EQUITY records. The one read is the header of each new 1MIN EQUITY day file, once (the operator approved it on 2026-12-16; about 2,227 on a first scan, then one a day), which writes an accepted `candle` record holding `EQ:NSE:<symbol>` for each stock, or a refused one. A candle day file is decoded only when a run or replay opens it. Left-out candle source-days get no record: they are worked out again at every scan.
- **Matrix holdings** (KQ14): an accepted matrix record holds each row's spot key and each future's key, with its Kite token (as text) and its header lot; a key in several segments appears once, with the last segment's values. Nothing keeps them in memory: `MatrixDays` (`catalogue/matrix.rs`) folds the accepted records one at a time into the `(date, expiry)` pairs each underlying holds, and the feed's and app's listings and spans read single keys from the table through its GIN index (`db/holdings.rs`).
- **`market_scan`** (`crates/ssp-app/src/jobs/market_scan.rs`), the job kind that replaced `registry_check`:
  1. lists the archive;
  2. scans each source-day with no record, or with a `refused` or `left_out` one (tried again at every scan); an `accepted` record is final. Each date's records are written in one transaction, and the stop flag is read between dates;
  3. writes the market rows over the accepted index chain days;
  4. lists the candle root, writes the EQUITY records, and deletes a refused candle record whose file is gone or newer than its `scanned_at`;
  5. rebuilds the catalogue from the records;
  6. queues the transcodes of the new dates.

  Its summary has `new_dates`, `indices_found`, `scanned`, `accepted`, `already`, `refused` and `left_out` (each `{source, date, reason}`), `market` and `candles`. **What queues it:** the app's start, the runner after each close, the candle watcher when the candle root changes, a builder run waiting on a listed chain day with no record, the admin (`POST /api/v1/admin/market/market-scan`, audited `market_scan_requested`), and a change that rewrites the market table from a date (`market::write_again`): an admin's sessions, special sessions or rates, and a rate import.
- **`ssp-app check scan --archive <dir> [--candles <dir>]`** (`check_scan.rs`) runs the scan over the folders as if no record existed, the EQUITY headers included, then builds the catalogue over what it found with no admin rows. It prints one JSON line: the job's summary with the record fields per source, the catalogue's counts (underlyings, instruments), and `vm_hwm_kib`, the process's peak resident memory after the scan and the catalogue build. It writes nothing and reads no database.
- **What replaced "registered" at each gate:**

  | gate | now |
  |---|---|
  | the catalogue | a listed chain day without an accepted record is in `unscanned_days` (was `unregistered_days`) |
  | a builder run or a sweep | a listed chain day in the range with no record queues one `market_scan` and requeues the job as `awaiting_scan` |
  | the replay store | a day is due to transcode once its sources' records are accepted (`DaySource::accepted`) |
  | a replay's open, its IV and payoff, `market/chain` | no accepted archive record at all: `409 scan_unread`; the day has no record: `409 awaiting_scan`; refused or left out: `422 source_refused`, naming the state and the reason |
  | `market/days`, `market/instruments`, `market/series` and `market/bars` | `409 scan_unread` until a scan has accepted a day |
  | a candle replay | no gate: a candle day has no scan to wait for |

  A candle file refused when a run or replay opens it leaves its day out with the status `refused_candle_file`, naming the file and the error, and writes a refused `candle` record; a read error of the disk stays a run failure.
- **No admin override** (KQ17): a refused or left-out source-day is not accepted by hand. It is scanned again at the next scan, and a replaced file is read again. The registry's withdrawn list and rebuild check are gone with it.

## 4. Keys in files and the API

- **Run files.** Fills, trades, events and every view's tables carry `key` (Utf8) where they carried `security_id`. Every run file is at `ssp_schema` 2 (`SSP_SCHEMA` in `results/mod.rs`, `SSP_SCHEMA` in the worker's `inputs.py`), and the readers accept 2 alone, refusing 1, another number, or none, by name.
- **The market tables** (the per-day market table and the minute table) stay at `ssp_schema` 1 (`MARKET_SCHEMA`, set per table in `results/table.rs` and in the worker's `inputs.py`) and stay readable.
- **No `instruments.json`.** What it held is read from the keys: a stock future charged on BSE is `SFUT:BFO`, and a fill's key against its stock's `EQ:NSE` key says which kind and venue charges it.
- **In the API and the feed:**
  - a key is the query parameter `key`, percent-encoded, never a path segment; several keys are the parameter repeated (`?key=…&key=…`), never a comma list;
  - a key that does not parse is `400` with its `KeyError` code; a numeric id, or a `security_id` parameter, is refused;
  - `kind` filters match exactly: `FUT` lists index futures and `SFUT` stock futures;
  - **a listing** of instruments needs an `underlying` and a `date` or an `expiry`, and is refused without them, naming what it lacks. Its rows come in key order, and its cursor is the last row's key (KQ15). There is no list of every contract;
  - the feed's `/instruments?key=` answers one instrument; `ssp-app`'s `GET /api/v1/market/instruments?key=` the same.
- **One canonical source per key** (`feed/address.rs`): an index spot comes from its own chain file's `spot_price`, India VIX from NIFTY's chain file, and another source only when a request names it with `origin`.

## 5. Candles

- A FYERS candle row maps to the same keys as the archive's (SID-9): `IDX`, `EQ`, `FUT`, `OPT`, `SFUT`, `SOPT`.
- **Tradingsymbols are spelled verbatim** (SID-10). A folder name holds `_` where the symbol holds `&` (`folder_name`), so M&M's chain is in the folder `M_M`; it is kept as M&M's by its folder and trades its options, keyed by the tradingsymbol in the file's header: the chain header's spot symbol must be `<exchange>:<symbol>-EQ` for the stock asked (`SOPT:NFO:M&M:…`). The four stocks of SID-10 are M&M, BAJAJ-AUTO, GVT&D and NAM-INDIA.
- **A bad file fails its day by name.** A file refused when a run or replay opens it (`not_a_tradingsymbol` among the reasons) leaves its day out as `refused_candle_file` and writes a refused scan record, which the next scan deletes once the file is replaced.

## 6. Why

Measured on the test stack on `beonedge` on 2026-12-15, with four years of FYERS candles in (the board's [e9-keys README](../../plans/next/board/e9-keys/README.md) "Why"):
- the registry held 1,192,720 keys: index options 254,038, stock options 921,474, stock futures 14,076, stocks 2,423, index futures 702, spots and VIX 7;
- every process held all of it, about 432 MiB;
- registering the candles took 2 h 06 m, decoding every frame of 603,953 files only to assign ids;
- its peak and per-run copies killed the test app at its 6 GiB cap;
- `ssp-feed` re-read the 336 MB log every 60 s inside a 256 MiB container;
- the same per-second run (straddle-jump, NIFTY, 9 days, on the VPS) took 86.8 s and 87.0 s with a peak RSS of 1,252 MiB over the full registry, and 66.0 s and 59.7 s with about 300 MiB over an archive-only one of 17,231 keys, with identical results.

## 7. What it replaced

- **The registry:** `crates/ssp-core/src/registry/`, its log `registry.v1.log`, its lock and its withdrawn list, `check register`, the `registry_check` job, the rebuild check and the admin's withdrawn form are gone from the code. The `registry/` folder is left on disk, unread, until the local session removes it; the compose file still mounts it for a rollback to the release before.
- **SID-1 to SID-7:** the decisions record says what replaced each.
- **The fresh start** (REL-5): `ssp-app admin fresh-start` and migration `0024_fresh_start.sql` remove every run, view, adjustment, analysis, sweep, walk-forward, hold-out and replay, with their shares, notifications and stored files, and keep users, strategies and their versions, the admin tables, settings, audit rows, the market table, the market data, the trial ledger and the family trial counts. Each kept trial's daily series is copied under `users/<owner>/trials/` and rewritten at `ssp_schema` 2. It is rule 9's one exception, this release only ([containers-and-deployment](../../manual/containers-and-deployment.md) "The fresh start").

## 8. Tests

| what | where |
|---|---|
| the key's size, order, fields and classifier | `tests/unit/core/instrument/key.rs`: `an_instrument_key_is_at_most_24_bytes`, `keys_sort_by_kind_exchange_name_expiry_strike_and_side`, `each_kind_refuses_the_fields_it_does_not_have`, `an_expiry_or_strike_past_its_width_is_out_of_range_naming_it`, `the_classifier_refuses_an_index_kind_on_a_stock_and_a_stock_kind_on_an_index` |
| the text form | `tests/unit/core/instrument/text.rs`: `every_fixture_key_prints_back_to_its_own_text`, `the_readme_examples_parse_to_their_fields`, `the_four_symbols_with_and_or_dash_round_trip`, `a_text_not_written_as_a_key_writes_it_is_refused_naming_its_field`, `an_unknown_kind_is_key_unknown_kind`, `an_all_digits_text_is_malformed_before_its_kind` |
| symbols | `tests/unit/core/instrument/symbol.rs`: `a_name_of_sixteen_bytes_is_out_of_range_naming_name`, `an_empty_name_a_colon_or_a_nul_is_malformed_naming_name`, `a_name_of_fifteen_bytes_and_a_multi_byte_name_are_kept_whole` |
| a day's key table | `tests/unit/core/instrument/day_keys.rs`: `slots_follow_first_appearance`, `a_repeated_key_is_refused`, `slot_and_key_answer_each_other` |
| golden outputs, ids as keys | `tests/unit/core/backtest/golden.rs`, `golden_seconds.rs`, `golden_seconds_replay.rs`, `golden_matrix.rs`, `golden_hybrid.rs`, `golden_candles.rs`, `golden_candle_replay.rs` |
| the quote guard | `tests/unit/core/sim/quote.rs`: `a_quote_whose_key_names_another_index_is_unknown_even_when_its_expiry_strike_and_side_match`; `quote_matrix.rs`: `matrix_contracts_never_borrow_another_key_symbol_expiry_or_source` |
| `lot_disagreement` | `tests/unit/core/backtest/matrix_hold.rs`: `lot_disagreement_is_reported` |
| run files at `ssp_schema` 2 | `tests/unit/core/results/table.rs`: `a_file_carries_ssp_schema_2_in_its_key_value_metadata`, `a_run_file_at_ssp_schema_1_is_refused_naming_its_version`, `the_market_tables_keep_ssp_schema_1`; `json.rs`: `a_json_file_carries_ssp_schema_2_and_reads_back`; `fills.rs`, `trades.rs`, `events.rs`: `a_fill_trade_and_event_key_is_written_as_text_and_read_back`; the worker's `tests/python/ssp_worker/test_inputs.py` |
| a BSE stock future charged from its key | `tests/unit/core/adjust/slippage_kind.rs`: `a_stock_future_on_bfo_is_charged_on_bse_from_its_key` |
| store v2 | `tests/unit/core/store/keys_file.rs`: `keys_file_round_trips`, `version_one_is_refused`, `a_day_whose_segments_give_one_key_different_lots_is_not_transcoded`; `previous_release.rs`: `the_previous_release_refuses_a_v2_day_four_ways`; `read_lots.rs` |
| scan records | `tests/unit/core/scan/archive.rs`, `candles.rs` (`the_decisions_equal_the_kept_ones_without_reading_a_day_but_the_equity_headers`, `m_and_m_s_chain_is_kept_as_its_stock_s_by_its_folder`), `mod.rs`; `tests/integration/app/source_days.rs` |
| `market_scan` | `tests/integration/app/market_scan.rs`: `each_source_day_gets_one_record_and_a_second_scan_scans_nothing`, `a_refused_day_is_scanned_again_at_the_next_scan`, `every_accepted_index_day_gets_its_market_row_and_a_lost_file_is_written_again`, `the_candle_root_is_listed_after_the_archive_and_keeps_its_dates_out_of_the_new_dates`, `after_a_scan_the_catalogue_lists_every_stock` |
| no candle reads | `tests/integration/app/no_candle_reads.rs`: `the_scan_and_the_catalogue_read_no_candle_file_but_one_equity_header_per_new_date`, `the_underlyings_answer_the_same_over_unreadable_candle_files` |
| `check scan` | `tests/integration/app/check_scan.rs`: `check_scan_prints_the_scan_the_job_makes_and_writes_nothing`, `check_scan_counts_the_catalogue_the_app_builds_from_its_records`, `check_register_is_gone_and_check_scan_needs_the_archive` |
| a refused candle file | `tests/integration/app/candle_refused.rs`: `a_refused_candle_file_leaves_its_day_out_is_recorded_once_and_forgotten_once_replaced` |
| SID-10 stock options on candles | `tests/unit/core/backtest/ohlc_stocks.rs`: `a_stock_option_on_m_and_m_runs_on_candles`, `a_stock_s_options_fill_on_its_candle_chain_by_its_own_lot_and_keys` |
| the feed by key | `tests/unit/feed/routes_listings.rs`: `every_route_refuses_a_security_id_and_names_the_key_form`, `a_percent_encoded_key_reaches_the_parser_whole`, `repeated_keys_ask_each_and_a_comma_list_is_one_text_refused`, `a_day_lists_its_keys_in_order_and_the_cursor_goes_on_after_the_last`, `one_instrument_is_asked_by_its_key_alone`; `tests/unit/core/feed/instruments.rs`; `tests/unit/core/feed/address.rs` |
| the app's market data by key | `tests/integration/app/market_data.rs`: `instruments_list_one_underlying_s_day_by_key_and_open_each_by_its_key`, `a_key_no_scan_holds_is_not_found_and_a_bad_kind_refused` |
| the admin's market page | `tests/integration/app/admin_market.rs`, among them `a_requested_scan_queues_a_market_scan_is_audited_and_shows_on_the_page`, `the_withdrawn_list_is_retired_and_its_route_answers_not_found`, `the_registry_check_route_is_retired_and_answers_not_found` |
| the fresh start | `tests/integration/app/fresh_start.rs`: `the_fresh_start_removes_results_and_keeps_the_rest`, `a_new_database_gets_no_fresh_start_row`, `every_table_is_classified`; `fresh_start_files.rs`: `the_fresh_start_keeps_each_trial_s_series_and_removes_every_result_folder_without_a_row`, `the_fresh_start_refuses_while_an_app_serves`, `every_kept_series_reads_at_ssp_schema_2_wherever_it_lay`, `the_command_refuses_without_a_data_folder` |
| memory | `tests/integration/app/scan_memory.rs`: `the_scan_and_catalogue_over_the_candle_fixtures_stay_under_their_ceiling`, `the_scan_does_not_grow_with_the_contracts_its_files_hold`; `tests/integration/feed_memory/main.rs`; `tests/unit/core/clock.rs`: `a_day_not_prefetched_is_counted_cold`; `tests/unit/app/memory.rs` |

# E9 T7: `ssp-feed` without the registry, addressed by key

**Task:** T7 of [E9](README.md). **Who:** the cloud agent. **Needs first:** T5 (store v2), T6 (scan records, and the feed's catalogue already reading them). **Owns:** the shared core feed (`ssp_core::feed`, its address and instrument types) and the app's market-data routes that run on it: the instrument lookup and listing, `series` and `bars`, the listing cursor and the chain's sides, and the replay series' name that its tests pair with them (step 8). T8 only uses them from the dashboard. Commit as `feat(feed): the feed by key, with no registry (SID-8, E9 T7)`.

**Why:** the feed reads the whole registry log at start and again every 60 s. That is 336 MB on the test stack, a 432 MiB table, inside a 256 MiB container (DEP-6; KQ0). It addresses instruments by a global id and pages its listing by id. The feed has no callers (KQ16): its Access audience was never set on `beonedge`.

## What exists (at `ec13969b`)

- **`crates/ssp-feed/src`:**
  - **`lib.rs`:** `registry_at` reads `<SSP_APP_DATA_DIR>/registry/registry.v1.log` whole (`:37-43`), and `feed_of` builds `Feed { registry }` (`:45-62`).
  - **`refresh.rs`:** `REFRESH` is 60 s (`:17`). `reload` calls `feed_of`, so it re-reads the log every minute, beside the archive listing and the tables (`:47-73`, `:75-89`). Since T6, `catalogue` (`:91-106`) reads the scan records.
  - **`config.rs`:** `data` from `SSP_APP_DATA_DIR` (`:27`, `:85`).
  - **`check.rs`:** `--registry` (`:22-28`, `:40`, `:71-94`).
  - **`routes.rs`:** `addresses(security_id, key)` joins both lists (`:29-37`), and `resolved` (`:39-64`) calls `Instrument::resolve(&feed.registry, …)`. `read_table` sets `security_id` (`:170`). `SecondsQuery.security_id` (`:189`), `SnapshotQuery.security_id` (`:261`); the snapshot row's id (`:303-304`).
  - **`routes_candles.rs:21`, `:53`, `:95`; `stream.rs:145`, `:162`; `held.rs:32`, `:42`:** the request-size weight counts both lists.
  - **`format.rs`:** `TableRow.security_id` (`:91`), the JSON entry (`:122-123`), the CSV header `ts,ist,security_id,key,…` (`:150`), the Arrow `security_id UInt32` (`:192`, `:200`).
  - **`routes_listings.rs`:** `InstrumentsParams` (`:46`), `instrument_json` with `security_id` (`:56-89`), `instruments` with its cursor parsed as a `u32` (`:91-122`, `:101`), and `instrument(address)` (`:124-138`). The routes are `http.rs:90-91`.
- **`crates/ssp-core/src/feed`:**
  - `Feed { archive, store, registry }` (`mod.rs:73-78`).
  - `address.rs`: `Instrument {key: Key, security_id: Option<u32>}`. `resolve` reads an all-digits address as an id, and anything else as a key looked up in the registry (`:9-30`). `Origin::of` matches on the registry's `Key` (`:67-100`).
  - `instruments.rs`: `InstrumentQuery.after: Option<u32>` (`:49-58`). `instruments` sorts every registry key by id and filters each with `days_seen` (`:115-144`); `instrument` takes the Kite token from the registry's latest attribute (`:146-165`).
  - `chain.rs:115`, `:185`, `:239` pass `self.registry`. `candles.rs:73-76`, `:108` and `field.rs:24-30` match on the registry's `Key`. `read_store.rs` maps a `Key` to an `InstrumentKey` (T5's private function).
- **The app runs the same core feed** for its market data routes:
  - `http/market_data.rs`: `feed_of` (`:44-59`, `registry_read`), `instrument_view` (`:126-143`), `instrument_query` (`:145-168`), `instruments` (`:170-182`), `instrument(Ids<u32>)` (`:184-195`);
  - `http/market_series.rs`: `SeriesParams` and `BarsParams` take `security_id: u32` (`:41-56`); `side_view` writes `security_id` (`:70-73`); `chain_view` looks it up (`:91-128`, `:101`); `resolved` (`:211-217`, used at `:226` and `:280`);
  - the routes: `http.rs:369-376`.

  Removing `Feed.registry` breaks them, so this task moves them to keys too (step 7), with their Rust tests. T8 keeps the dashboard's callers and checks that the routes answer as step 7 defines them.
- **The replay series' name** (`http/replays/iv.rs:75-104`, `option_id` and `named` → `answer["security_id"]`, called from `http/replays.rs:212-222` with `state.catalogues.registry()`). Five replay tests pair it, or a chain side, with these routes: `tests/integration/app/replays/iv.rs:177-200` compares it with the chain side's `security_id`; `replays/series.rs:38-45` and `replays/leg_rows.rs:24-41` ask `market/series` by a chain side's id; `replays/straddle_vwap.rs:197-200` asks it by the series' name; `replays/stocks.rs:74-85` opens `/market/instruments/{security}` by it. They break when the chain sides and series move to keys, so the name moves here too (step 8).
- **Since T6** the routes above read `Catalogues::registry()`, which `market_scan`'s `still_register` keeps written until T9. After this task none of them reads it.
- **Lists of instruments:** `addresses` (`routes.rs:28-36`) splits `security_id` and `key` on `,`.

## What to build

1. **No registry.**
   - `Feed` loses `registry`, and `lib.rs` loses `registry_at`. `FeedConfig` loses `data`: the feed no longer reads `SSP_APP_DATA_DIR`.
   - `check` loses `--registry`, and an unknown flag is refused as today. The check answers listing routes without scan records: no matrix holdings and no dates from records.
   - `reload` reads the archive listing, the tables and, since T6, the scan records (only when their count or newest `scanned_at` has changed). It reads no registry.
2. **Addresses are keys.**
   - `feed::address::Instrument` goes. Routes carry `InstrumentKey`, and `parse_address(&str) -> Result<InstrumentKey, FeedError>` is `InstrumentKey::parse`, then the classifier's check (`key_kind_mismatch`, where a key meets the classifier, README).
     - An all-digits address is refused by T2's one digit rule (`KeyError::NumericId`, `400 key_malformed`, its message saying a key, not a number, is wanted). The feed adds no digit check of its own.
   - A new `FeedError::Key(KeyError)` answers `400`, with T2's error name as its `code`.
   - The query parameter is `key`, percent-encoded, never a path segment. Several keys are the parameter repeated (`?key=a&key=b`), never a comma list: SID-10 lets a symbol hold any character but `:` (README). `addresses` stops splitting on `,`, and the query structs read every `key` value with a parser that keeps repeats (for example `form_urlencoded::parse` over axum's `RawQuery`; the crate is in `Cargo.lock` already).
   - `security_id` leaves every query struct. A request that still names it answers `400 bad_request`, "security_id is retired: address instruments with key=…".
   - `addresses(key)`, `resolved`, `held.rs`' `Shape` and the stream count `key` alone.
   - `Origin::of(&InstrumentKey, asked)` matches on `Kind`:
     - `Idx` is its chain (`INDIAVIX` NIFTY's), or `index_fno` when asked;
     - `Fut` is `index_fno`;
     - `Eq` and `Sfut` are `stocks`;
     - `Sopt` is `404 no_data`, "a stock option, which only the candle files hold", as today.
   - `candles.rs` and `field.rs` match on `Kind` the same way. T5's mapping function in `read_store.rs` goes: `members_of` takes the `InstrumentKey`.
3. **Rows carry `key` alone.**
   - `TableRow` loses `security_id`. JSON rows are `{"ts", "key", fields…}`.
   - The CSV header is `ts,ist,key,<fields>`; Arrow drops its `security_id` column.
   - The snapshot and candle rows and the stream frames lose it too.
4. **The instrument listing, `GET /instruments`.**
   - **A listing** needs `underlying` and one of `date` or `expiry`; with both, `expiry` filters the day. Missing either answers `400 bad_request`, naming the parameters.
     - With `date`, it lists that day's contracts of the underlying:
       - its options and its chain spot come from the chain day's `DayKeys`: the store's `keys.bin` when the day is stored, else built from the archive's axes by T5's slot rules (one function shared with `SourceGrid::chain`);
       - its index future, the `index_fno` spot, its stock and its stock futures come from that date's accepted matrix records' holdings;
       - `underlying=INDIAVIX` lists `IDX:NSE:INDIAVIX` from NIFTY's chain day.
     - With `expiry` and no `date`, it reads each accepted chain day of the underlying whose header expiry is that date (from the listing's `IndexDay`s and the `ScanIndex`), one day at a time, and unites their keys. It adds the futures of that expiry from the matrix records. It reads at most the days of one expiry.
     - `kind` takes `IDX`, `EQ`, `FUT`, `OPT`, `SFUT`, `SOPT`, each matching its own kind only: `FUT` no longer matches a stock future. `q` matches words as `word_fits` does today. `limit` stays at most 1,000.
   - **Order and cursor:** rows sort by `InstrumentKey`'s `Ord`. The cursor is the last row's key text: the next page holds the keys greater than it. A cursor that does not parse is refused as a key is, by its `KeyError` (`400 key_malformed`, …).
   - **`first_date` and `last_date`** are archive days only, from scan records:
     - a key that matrix holdings name takes the first and last accepted record holding it, over chain records too for an index spot;
     - an option takes the first and last accepted chain day of its underlying whose header expiry is its expiry, which are the days its expiry was the chain file's;
     - India VIX takes NIFTY's accepted chain days.

     The matrix spans for a page are read in one query (`holdings @> …` uses T6's GIN index). No process keeps a table of keys.
   - **The reads,** added to `crates/ssp-app/src/db/source_days.rs`, where T6 put the records' queries. The feed includes that file by `#[path]` (T6 step 3, as `ssp-feed/src/db.rs` includes `db/tables.rs`), so its reads and the app's routes' are these same two functions:
     - `spans(pool, keys: &[InstrumentKey]) -> sqlx::Result<BTreeMap<InstrumentKey, (Date, Date)>>`: for each key the accepted matrix records hold, the first and last date holding it, in one query; a key no record holds is absent;
     - `holding(pool, key: &InstrumentKey, on: Option<Date>) -> sqlx::Result<Option<(Date, Holding)>>`: the accepted record of `on` holding the key, or with `on` `None` the latest one; its `kite_token` is the `broker_token`.
   - **`broker_token`** comes from matrix holdings: the listed date's token on a `date` listing; the latest accepted record holding the key on an `expiry` listing or a lookup. Options have none.
   - **The row:** `{"key", "kind", "exchange", "underlying", "tradingsymbol"?, "expiry"?, "strike_paise"?, "option_type"?, "first_date"?, "last_date"?, "broker_token"?, "has_seconds": true, "candle_timeframes": []}`. It lists archive contracts only, so `has_seconds` is always true. `meta.next_cursor` and `x-next-cursor` carry the cursor.
5. **One instrument, `GET /instruments?key=<key>`.** It takes `key` alone; a listing parameter beside it answers `400 bad_request`. It answers the row with `broker_token`, or `404 unknown_security` when no accepted record or chain day holds the key. `GET /instruments/{address}` is removed and answers `404`.
6. **Memory.** In memory the feed holds the archive listing, the tables, the `ScanIndex` (no keys) and T6's `MatrixDays`, which are keyed by underlying. A request holds at most one day's `DayKeys` at a time, beside its existing read limits (`STORE_READ_BYTES`, `READER_BYTES`, the pool).
7. **The app's market-data routes** (`ssp-app`), on the same core feed:
   - **`ApiError::key_refused(field: &str, error: &KeyError)`** in `http/error.rs`: `400`, `error.code` the KeyError's name (`key_unknown_kind`, `key_malformed`, `key_out_of_range`, `key_kind_mismatch`), a message naming the text and the field, and one detail `{"path": field}`. Every app route refuses a key through it, T8's too. A key that parses is then checked against the classifier where it meets one (KQ2, T2's `check_kind`).
   - **`GET /api/v1/market/instruments`** answers two forms. The path route `/api/v1/market/instruments/{security_id}` and `market_data::instrument` go (`http.rs:373-376`).
     - `?key=<percent-encoded>`: one instrument, as `instrument` answered (`instrument_view` plus `"attributes": {"kite_token"}`), through step 5's lookup. Any other parameter beside `key` is `400 validation_failed` naming it. A key that no scan record holds is `404 not_found`, as an unknown id was.
     - Otherwise a page. `underlying` is required, and `date` or `expiry` (KQ15). Missing ones are `400 validation_failed` with details `{"path":"underlying","problem":"required"}` and `{"path":"date","problem":"a date or an expiry is required"}`. `InstrumentsQuery` gains `expiry` and `key`. `kind` takes the six kind names, each matching its own kind only, as step 4's. `cursor` is the previous page's last key, parsed and refused like `key` (path `cursor`). `next_cursor` is the last row's key text, or `null`.
     - `instrument_view` drops `"security_id"`. `"kind"` is the key's kind name, `"underlying"` its name. `first_date` and `last_date` are `null` when the core gives none.
   - **Series and bars:** `SeriesParams.key: String` and `BarsParams.key: String` replace `security_id`. `resolved(feed, key, origin)` (`market_series.rs:211-217`) parses the text, refuses through `key_refused("key", …)`, checks the kind, and answers the `InstrumentKey` with its `Origin`: `feed::address::Instrument` is gone (step 2). A request with `security_id` and no `key` is `400` naming `key`.
   - **The chain's sides:** `side_view(cell, key: Option<&InstrumentKey>)` writes `"key"`. `chain_view` (`:91-128`) builds each side's key from the classified index, the chain's expiry, the strike and the side, with no lookup. An index the classifier does not list gives `"key": null`, as the id was. The replay's chain answers through the same `chain_at` (`http/replays.rs:174`).
   - `feed_of` takes no registry, and the app reads holdings and spans through `db/source_days.rs`' `spans` and `holding` (step 4).
8. **The replay series' name by key** (built here, not in T8, so the five replay tests under "What exists" stay green). `iv.rs`: `option_id` becomes `option_key(day, of) -> Option<InstrumentKey>`, T3's `option_key` over the day's underlying, expiry, strike and side. `named(answer, day, of)` writes `answer["key"]`: the option's key on a chain day, `EQ:NSE:<symbol>` on a stock day; an index's spot series names none, as now. `http/replays.rs:212-222` no longer reads `state.catalogues.registry()`, so after T7 no route reads it; `still_register` keeps writing it until T9 deletes both.

**What each feed route becomes** (T11 rewrites `docs/manual/feed-api.md` from this):

| Route | Request | Answer |
| --- | --- | --- |
| `GET /health` | unchanged | unchanged |
| `GET /underlyings` | unchanged | the catalogue from scan records (T6): `unregistered_days` is now `unscanned_days` |
| `GET /days` | unchanged | unchanged |
| `GET /instruments` | `underlying` and `date` or `expiry` (both required as above); `kind` adds `SFUT` and `SOPT`; `q`, `limit` ≤ 1,000; `cursor` is a key's text | rows as step 4, with no `security_id` |
| `GET /instruments?key=` | `key` alone | one row with `broker_token`, or `404 unknown_security` |
| `GET /instruments/{address}` | removed | `404` |
| `GET /candles` | `key` (≤ 20) for `security_id` | bars without `security_id` |
| `GET /seconds` | `key` (≤ 50) | rows `{ts, key, fields…}`; CSV `ts,ist,key,…`; Arrow without `security_id`. The cursor `<ts_ms>-<instrument>` is unchanged. |
| `GET /snapshot` | `key` (≤ 200) | rows `{key, fields}` |
| `GET /chain` | unchanged | unchanged (it held no id) |
| `GET /stream` | `key` (≤ 50) or `underlying` | frames as `seconds` rows |
| any route | `security_id=…`, or an all-digits key | `400 bad_request`, or `400 key_malformed`, naming the key form |

## Tests

Each is first seen failing on its assertion. Name the control in the commit body. Add new files to their `main.rs`.

1. **`tests/unit/core/feed/address.rs`:**
   - every fixture key parses and prints back;
   - `1042` is `key_malformed` (T2's `NumericId`), its message saying a key is wanted;
   - `OPT:NFO:RELIANCE:2026-11-27:250000:CE` is `key_kind_mismatch`;
   - `SOPT:NFO:M&M:2026-12-29:350000:CE` parses, and `Origin::of` answers `no_data`.

   Control: accept digits as before.
2. **`tests/unit/core/feed/instruments.rs`:**
   - `a_day_lists_its_own_contracts`: NIFTY on the fixture day, with the keys from the stored day equal to those from the archive;
   - `the_listing_runs_in_key_order`: a 990,000-paise strike before a 2,420,000-paise one. Control: sort by text.
   - `the_cursor_resumes_after_its_key`;
   - `an_expiry_lists_each_of_its_days`;
   - `a_listing_needs_an_underlying_and_a_date_or_an_expiry`;
   - `a_kind_matches_its_own_kind_only`: `kind=FUT` lists no stock future, and `kind=SFUT` no index future. Control: let `FUT` match both.
3. **`tests/unit/feed/format.rs`:** the CSV header is `ts,ist,key,ltp`; the Arrow schema and the JSON rows have no `security_id`. Control: the old header.
4. **`tests/unit/feed/routes.rs`, `routes_candles.rs`, `stream.rs`, `held.rs`:**
   - `security_id=1` answers `400` on each route;
   - `key=EQ%3ANSE%3AM%26M` reaches the parser as `EQ:NSE:M&M`;
   - `key=IDX:NSE:NIFTY&key=IDX:NSE:INDIAVIX` asks two instruments, and `key=IDX:NSE:NIFTY,IDX:NSE:INDIAVIX` is one text, refused `key_malformed`;
   - 51 keys on `seconds` answer `413`;
   - `held` weighs `key` alone.

   Control: keep `security_id` in the query structs.
5. **`tests/unit/feed/config.rs` and `check.rs`:** a config with `SSP_APP_DATA_DIR` set equals one without it; `check --registry x` is refused as an unknown flag. `tests/integration/feed/binary.rs:38` changes with it: `check --archive /a` alone now names the next flag it needs, `check needs --admin`, where it named `--registry`.
6. **`tests/integration/feed/instruments.rs`** (new). It seeds `source_days` with two `STOCKS` records holding `EQ:NSE:RELIANCE` (Kite token 738561) and `SFUT:NFO:RELIANCE:2026-11-27`.
   - `?key=EQ%3ANSE%3ARELIANCE` answers both dates as `first_date` and `last_date`, and `broker_token` `"738561"`;
   - the listing `underlying=RELIANCE&date=…` lists both keys, with their tokens;
   - a key no record holds answers `404 unknown_security`.

   Control: read the token from the registry.

   **The two reads** (`tests/integration/app/source_days.rs`, T6's file): over three seeded `STOCKS` records, `spans` gives each key's first and last date in one call and leaves out a key no record holds; `holding` gives the asked date's record, or with no date the latest. **Control:** `holding` ordered oldest first.
7. **`tests/integration/feed_memory/main.rs`** (new test target `feed_memory` in `crates/ssp-feed/Cargo.toml`, one test, so nothing else runs in its process):
   - **Setup:** it starts the built `ssp-feed` (`CARGO_BIN_EXE_ssp-feed`, as `tests/integration/feed/binary.rs` does) in development mode on loopback, over:
     - the fixture archive;
     - a store holding the transcoded fixture days;
     - a test database whose `source_days` holds 1,000 accepted matrix records of 1,000 holdings each, about twice the live archive.
   - **Run:** it waits for `/health` to list the days, then asks `/underlyings`, a NIFTY `date` listing, a lookup, a `seconds` page and a `chain`.
   - **Check:** it reads `VmHWM` from `/proc/<pid>/status`, and asserts it is at most `PEAK_RSS_CEILING_MIB = 160`, room for the 64 MiB request pool inside the 256 MiB cap.
   - The commit body gives the peak measured. A counting allocator would need `unsafe impl GlobalAlloc`, which the workspace denies, so this test measures the process.
   - **Control:** on the T6 commit, with a 500,000-key log written by `RegistryWriter` into the feed's `SSP_APP_DATA_DIR` (a step added for the control run only), see the ceiling fail.
8. **The app's routes** (step 7; `tests/integration/app/`). T8 does not rebuild them:
   - `market_data.rs`: `instruments_list_one_underlying_s_day_by_key_and_open_each_by_its_key` replaces `instruments_search_pages_and_each_opens_by_its_id` (`:63-90`), and `a_key_no_scan_holds_is_not_found_and_a_bad_kind_refused` replaces `:92-100`. It pages NIFTY 2026-10-29 by 2: `next_cursor` is the last item's key, the second page's keys all sort after it with none repeated, and `?key=` answers the same row with its `attributes`. **Control:** at HEAD the answer has `security_id` and a numeric cursor.
   - `market_data.rs`, `a_listing_needs_an_underlying_and_a_day_or_an_expiry`: `?q=NIFTY` is 400 naming `underlying`, `?underlying=NIFTY` is 400 naming `date`, and `?underlying=NIFTY&expiry=<fixture expiry>` is 200. **Control:** 200 at HEAD.
   - `market_data.rs`, `a_text_that_is_no_key_is_refused_by_its_error_name`: `?key=72` → `key_malformed`, `?key=BOND:NSE:X` → `key_unknown_kind`, `?key=EQ:NSE:ABCDEFGHIJKLMNOP` → `key_out_of_range`, `?key=OPT:NFO:RELIANCE:2026-11-27:100000:CE` → `key_kind_mismatch`, `cursor=72` → `key_malformed` with path `cursor`, and the old path `/instruments/72` → 404. **Control:** the path answers 200 at HEAD.
   - `market_data.rs:122-159` (`with_matrices`): NIFTY's futures are asked with `kind=FUT` and M&M's with `kind=SFUT`, and each item's `kind` is that kind; `kind=FUT` lists no M&M future. The M&M row at `:146` has `key` `EQ:NSE:M&M`, and `?key=EQ%3ANSE%3AM%26M` opens it. `without_an_archive_the_routes_are_unconfigured` (`:102-110`) asks `?key=IDX:NSE:NIFTY` instead of `/instruments/1`. **Control:** at HEAD M&M's futures answer `"kind": "FUT"`.
   - `market_series.rs`: `spot()` (`:6-14`) returns the key. The chain test (`:17-41`) asserts `side["key"]` equals the key built from the row's strike and the chain's expiry. Series and bars (`:52-100`) ask `?key=`. New: `a_series_asked_by_a_number_is_refused`, where `?security_id=246&date=…` is 400 naming `key`. **Control:** 200 at HEAD.
   - `route_table.rs:156`: the `{security_id}` route goes, with its placeholder at `:189`. The isolation and CSRF tests iterate this table.
9. **`tests/integration/feed/tables.rs`, `scan_records_reload_only_when_their_count_or_newest_scan_changes`**, through the feed's role as the file's test reads its tables. After one reload, a record's holdings are updated in place with its `scanned_at` kept: a second reload still answers the old holdings. With its `scanned_at` moved on, a third answers the new ones. Make the reload's function public to the test if it is not. **Control:** reload the records every time, and see the second reload answer the new holdings.
10. **The replay series' name** (step 8; `tests/integration/app/replays/`):
    - `series.rs`: `a_chain_day_s_option_series_names_its_key` (`"key": "OPT:NFO:NIFTY:…"`) and `a_stock_day_s_spot_series_names_its_equity_key`. **Control:** `security_id` at HEAD.
    - The five tests under "What exists" read `key` where they read `security_id`: `iv.rs:177-200` compares the series' `key` with the chain side's, and the index spot's series has none; `series.rs:38-45` and `leg_rows.rs:24-41` ask `market/series?key=` by the chain side's key; `straddle_vwap.rs:197-200` by the series' `key`; `stocks.rs:74-85` opens `market/instruments?key=` by it.

## Acceptance

- `grep -rn "registry\|security_id" crates/ssp-feed/src crates/ssp-core/src/feed | grep -v "registry::register::\(underlying_of\|source_of\)\|registry::key::Index"` finds nothing. Those imports stay until T9 moves them (T5's grep excludes `source_of` and `underlying_of` the same way): they name a source or classify an index, never an id (`feed/address.rs:4`, read at `:62`).
- `ssp-feed` reads no `registry.v1.log` and no `SSP_APP_DATA_DIR`. Its 60 s reload reads the scan records only when they changed.
- The memory test passes under its ceiling. The local session checks the container on `beonedge` against 256 MiB.
- Every route answers as the table says, keys only. No route takes a numeric id, and several keys are always the parameter repeated.
- In `ssp-app`, `http/market_data.rs`, `http/market_series.rs` and `http/replays/iv.rs` hold no `security_id` and no registry but the same two imports (`iv.rs:14-15`, `market_series.rs:23`, with `Key` gone from their lists), `http/replays.rs` reads no `catalogues.registry()`, `GET /api/v1/market/instruments` is in the route table once, and `feed::address::Instrument` exists nowhere.

## Out of scope

- The dashboard's callers of the app's market routes, and every other app route by key, the candle chain route among them (T8).
- `still_register` and `Catalogues::registry()`, which no route reads after this task (T9 deletes them).
- The `SSP_REGISTRY_ROOT` mount and the feed's `SSP_APP_DATA_DIR` in `release_manager/stacks/*/compose*.yml` (T9 or the local session): the feed ignores them after this task.
- Candle data in the feed (BAR-4: `source=candles` stays `422 unconfigured`).
- `docs/manual/feed-api.md` and the feed plan (T11).

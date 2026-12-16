# E9 T5: the replay store v2, each source-day numbering its own contracts

**Task:** T5 of [E9](README.md). **Who:** the cloud agent. **Needs first:** T2 (`InstrumentKey`, its text form, `KeyError`). It is built after T4 in the order of work, so T3's `RowLegs` lots exist for step 10's store lots. Commit as `feat(store): store v2, a key table per source-day (SID-8, E9 T5)`.

**Why:** a v1 stored source-day numbers its securities by the rank of each global registry id, so writing a day needs the registry (`securities.bin`, the ids in `grid.bin`'s axes and in `day.json`). In v2 each source-day numbers its own contracts: slot `i` is entry `i` of its `DayKeys`. The market data and the cache stay where they are (SID-8): `v2/` sits beside `v1/` in the same cache root.

## What exists (at `ec13969b`)

- **Layout:** `<cache>/v1/manifest.json` indexes `<cache>/v1/<date>/<generation>/day.json`. Each source folder (`index/<UNDERLYING>`, `stocks`, `index_fno`) holds `grid.bin`, `ts_ms.col`, `securities.bin` and one `.col` per field. Builds stage in `<cache>/.building/` (`store/publication.rs:73`).
- **`"v1"` is spelled in four places:** `store/publication.rs:161`, `store/publication_files.rs:21` (`"v1/manifest.json"`), `store/catalog.rs:124` and `store/budget.rs:121`.
- **Lots:** a v1 store day keeps no lot. Its `MatrixDay` is built by `MatrixAssembly` (`archive/matrix/assembly.rs:40-46`), so from T3 a store-backed day reports no `lot_disagreement` where its archive day reports one (T3 step 8).
- **`store/grid.rs`:**
  - `GridError` (`:8-31`), with `Unregistered` (`:12`) and `Identity` (`:14`);
  - `MatrixRowIds {symbol, spot: u32, futures: Vec<(Date, u32)>}` (`:34-38`), `Axis::Chain {expiry, strikes, ids}` and `Axis::Matrix` (`:47-54`), `Axis::ids` (`:75`);
  - `SourceGrid.ids` (`:126`), `ids()` (`:152`), `present` and `presence_bitmap` by binary search over the ids (`:175-191`), `mask_block` (`:193`), `complete` with its "not contributed" check (`:226-259`).
- **`store/source_grid.rs`:** `SourceGrid::chain(day, registry, limit)` (`:16-81`) and `::matrix(scan, registry, limit)` (`:83-166`) look every key up in the registry (`lookup`, `:193-197`). `preflight` takes the day's id list from `registry.source_days` and fails `GridError::Unregistered` (`:207-217`).
- **`store/grid_file.rs`:**
  - `GRID_MAGIC`, `TIME_MAGIC`, `SECURITY_MAGIC` and one `VERSION: u16 = 1` (`:10-13`);
  - `security_bytes` (`:50-60`), `SourceGrid::read(source, date, manifest, [grid, times, securities], limit)` (`:62-101`), `put_axis` (`:141-174`), `read_chain_axis` (`:226-243`), `read_matrix_axis` (`:245-265`), `read_securities` (`:283-298`).
- **`store/manifest.rs`:**
  - `REQUIRED_ARTIFACTS` names `securities.bin` (`:13`);
  - `SourceManifest.ids` (`:90`) must be non-zero and ascending (`:209-210`, `:215-218`);
  - `Manifest::default` and `DayManifest::new` write `ssp_schema` 1 (`:150`, `:271`), and `schema` accepts 1 only (`:314-320`).
  - `store/manifest_fs.rs:18` names the two `.bin` artifacts. `store/manifest_grid.rs:21-73` hashes the ids into `grid_sha256` under the tag `SSPGRIDMETA1`.
- **Transcode:**
  - `transcode_chain(job, underlying, registry)` (`store/transcode.rs:81-95`); `write_source` writes the three metadata files (`:117-121`); `securities_of` maps ids to positions (`:209-220`); `CHAIN_LEADING_IDS` (`:22`).
  - `transcode_matrix(job, kind, registry)` (`store/transcode_matrix.rs:89-102`); `rows_of` (`:138-157`).
  - `transcode_day` (`store/transcode_day.rs:9-27`) passes the registry to both, and takes its sources from `DaySource::registered` (`store/day_sources.rs:22-33`).
- **Readers:**
  - `StoredSource::open` reads `securities.bin` (`store/read.rs:62-90`). `store/read_chain.rs:90` and `:151-157` join axes to positions through `securities_of`; `store/read.rs:254-290` does so through `rows_of`.
  - The feed's `members_of` maps a key to a global id (`feed/read_store.rs:84`), binary-searches the stored ids (`:85`), and asks `grid.present(member.sid, …)` (`:181`).
- **`ssp-app check store`:** it reads the registry log to transcode (`check_store.rs:97-105`, `:157-195`) and reports `manifest.ids.len()` (`:151`). Its `--registry` flag is in `cli.rs:27`, `:75-80` and `:252-300`.

## What to build

1. **`DayKeys`**, in `crates/ssp-core/src/instrument/day_keys.rs`, re-exported from `instrument`:
   - `DayKeys` holds the keys in slot order, and a lookup from key to slot: the slots sorted by their key, searched by binary search.
   - Methods: `from_keys(Vec<InstrumentKey>) -> Result<Self, DayKeysError>`, `slot(&InstrumentKey) -> Option<u32>`, `key(u32) -> Option<InstrumentKey>`, `keys() -> &[InstrumentKey]`, `len`, `is_empty`, `heap_bytes`.
   - `DayKeysBuilder` gives an unseen key the next slot and an old key its own: `slot(InstrumentKey) -> Result<u32, DayKeysError>`, then `finish() -> DayKeys`.
   - `DayKeysError::Repeated { key }` ("`<key>` appears twice in a source-day's key table") and `TooMany` (past `u32`).
2. **Slot order is the axis order**, as the registry derived a day's keys (`registry/register.rs:211-249`), now numbered in first appearance. The kept frames are walked in order.
   - **Chain:** each new axis gives `IDX:<NSE|BSE>:<UNDERLYING>`, then `IDX:NSE:INDIAVIX`, then each strike in the frame's own order, CE before PE: `OPT:<NFO|BFO>:<UNDERLYING>:<expiry>:<strike_paise>:<CE|PE>`.
   - **Matrix:** each segment's header, the first time a frame uses it, gives each row in header order: its spot key, then each future in header order.
     - `index_fno` spots are `IDX:<NSE|BSE>:<name>` and its futures `FUT:<NFO|BFO>:<name>:<expiry>`.
     - `stocks` spots are `EQ:NSE:<symbol>` and its futures `SFUT:NFO:<symbol>:<expiry>` (SID-9).
   - The exchanges come from the classifier (`exchange::exchange_of`), as `Index::classified` gives them today.
   - Every axis cell then names a slot, and every slot is contributed by some capture.
3. **Grid types** (`store/grid.rs`):
   - `SourceGrid.ids` becomes `keys: DayKeys`, and `ids()` becomes `keys() -> &DayKeys`.
   - `Axis::Chain` holds `slots: Vec<u32>`. `MatrixRowIds` becomes `MatrixRowSlots {symbol, spot: u32, futures: Vec<(Date, u32)>}`, every `u32` a slot.
   - `present(slot, second)` and `presence_bitmap(slot)` index the bitmaps by slot directly: no search.
   - `complete` keeps the presence building and drops the not-contributed check, which slots taken from the axes cannot fail. `heap_bytes` counts `DayKeys::heap_bytes`.
4. **`GridError`:** `Unregistered` and `Identity` go. Add:
   - `Unclassified(String)`: "`<name>` has no classifier row, so it has no key";
   - `Key(KeyError)`: a strike or symbol that T2's key refuses, such as a symbol over 15 bytes;
   - `DayKeys(DayKeysError)`;
   - `Manifest(String)`: a read that disagrees with `day.json`, which `grid_file.rs:99` maps to `Identity` today.

   `kind()` names them `unclassified`, `key`, `day_keys` and `manifest`.
5. **`SourceGrid::chain(day, limit)` and `SourceGrid::matrix(scan, limit)`** take no registry. Build the `DayKeys` from the axes first (metadata only), then run `preflight`'s memory and grid checks with `keys.len()`. `lookup` and the registry half of `preflight` go.
6. **The files, little-endian, with version `u16 = 2` in every metadata file.** `VERSION` in `grid_file.rs:13` becomes 2, so `grid.bin` and `ts_ms.col` carry 2. Each `.col` keeps its own footer version, 1: its bytes do not change, and a block's security index is now the slot.
   - **`grid.bin`:** as v1 (store plan §3, "Column files"), with slots where v1 had ids. A chain axis is `u32` expiry, `u32` strikes and their `i64`, then `u32` slots and their `u32`. A matrix row is the `u16` symbol length and its UTF-8, the `u32` spot slot, the `u8` futures count, and each future's `u32` expiry and `u32` slot.
   - **`keys.bin`** (new; it replaces `securities.bin`):
     - `SSPKEYS\0`, version `u16 = 2`, two zero bytes;
     - `u32` count, `u32` bitmap stride;
     - in slot order, each key's text (SID-8: text on disk, never the packed bytes) as `u16` length and UTF-8, then its header lot as a `u8` flag (0 none, 1 known) and a `u32`;
     - each slot's presence bitmap, in slot order.

     The reader parses each text with `InstrumentKey::parse` (`GridError::Key`), builds `DayKeys::from_keys` (`GridError::DayKeys`), and refuses a flag other than 0 or 1, trailing bytes (`Error::Length`), or another magic or version (`Error::Header`).
   - **The lots are kept in `keys.bin`, beside each key** (chosen over `day.json`: the lot belongs to the key, and `day.json` stays small).
     - A matrix key's lot is its header row's `lot_size`: a stock's for its `EQ` key, each future's for its key. An index spot, every chain key and a header lot that is absent have flag 0 (rule 5: no lot, never 0).
     - A key listed by several segments with the same lot keeps that lot. **Where two segments give one key different lots, the day is not transcoded.** `transcode_matrix` refuses it with `StoreError::LotSegmentsDisagree { key, date }`. So that day stays read from the archive, which reports each frame's own lot, and results are the same either way (the local session's choice, 2026-12-16).
     - `SourceGrid` gains `lots: Vec<Option<u32>>`, indexed by slot; `DayKeys` holds keys only.
   - `security_bytes` and `read_securities` are replaced by `key_bytes` and `read_keys`. `SourceGrid::read` takes `[grid, times, keys]`.
7. **Manifest v2** (`store/manifest.rs`):
   - `REQUIRED_ARTIFACTS` becomes `["grid.bin", "ts_ms.col", "keys.bin"]`, and `manifest_fs.rs:18` accepts `keys.bin` in place of `securities.bin`.
   - `SourceManifest.ids` becomes `slots: u32`, the key table's length. `validate` drops the ascending-id checks; `(0, None, None)` needs `slots == 0`, and a source with frames needs `slots > 0`. `validate_grid` compares `slots` with `grid.keys().len()`.
   - `Manifest::default`, `DayManifest::new` and `schema` use one constant, `STORE_SCHEMA: u32 = 2`. A day of schema 1 is refused as `ManifestError::Unsupported(1)`, kind `schema`.
   - `grid_digest` (`manifest_grid.rs`) uses the tag `SSPGRIDMETA2`. It hashes every key's text, length-prefixed, in slot order, where it hashed the ids, and the axes' slots where it hashed their ids.
8. **The folder:** one constant `VERSION_FOLDER: &str = "v2"` in `store/layout.rs`, used at the four places above.
   - `.building/` stays at the cache root, as today.
   - Nothing reads, evicts, moves or deletes `<cache>/v1/`. The local session deletes it by hand once the release is accepted (KQ18).
   - The store's budget counts `v2/` alone, so the disk holds v1's bytes beyond the budget until then.
9. **Transcode:**
   - `transcode_chain(job, underlying)` and `transcode_matrix(job, kind)` take no registry, and `write_source` writes `keys.bin`. `transcode_matrix` takes each key's lot from its segments' headers (step 6).
   - `securities_of` and `rows_of`'s search go: an axis already holds slots. `CHAIN_LEADING_IDS` becomes `CHAIN_LEADING_SLOTS`.
   - `transcode_day(job, registry, …)` still takes the registry, for `DaySource::registered` alone. T6 replaces that gate with the scan records, and then `store/` names the registry nowhere.
10. **Readers:**
    - `StoredSource::open` reads `keys.bin`.
    - `read_chain.rs` and `read.rs` take positions from the axes' slots.
    - **A store day's lots:** `MatrixAssembly` gains each row's `spot_lot` and `future_lots` (T3's `RowLegs` fields), and `store/read.rs` (`:254-290`) passes them from `SourceGrid.lots` by slot. Candle and exposure days still pass none. So `MatrixDay::lot_size` and `lot_disagreement` behave the same on a store-backed day as on its archive day.
    - In `feed/read_store.rs`, `Member` becomes `{ slot: u32 }`, and `members_of` asks `stored.grid().keys().slot(&key)`. A key the stored day lacks still sends the group to the archive, as today.
    - Until T7, the feed's `Instrument.key` is the registry's `Key`. Map it to an `InstrumentKey` variant by variant (`IndexSpot` → `Idx`, `IndiaVix` → `Idx` `INDIAVIX`, `IndexOption` → `Opt`, `IndexFuture` → `Fut`, `Stock` → `Eq`, `StockFuture` → `Sfut`, `StockOption` → `Sopt`) in a private function of `read_store.rs`. Never map it through `Key::spelling`, which spells stock derivatives `FUT:` and `OPT:`. T7 deletes the function.
    - `present` takes `member.slot`.
11. **`ssp-app check store`** drops `--registry`: `cli.rs` usage, `StoreArgs.registry` and `parse_store`, and `check_store.rs:97-105`. It reports `slots`, where it reported `securities: manifest.ids.len()` (`:151`).

**Why the previous release refuses a v2 day** (id map §9 Q7). Slots 0..n would pass its id checks. Its feed would then binary-search a global id among them and silently pick the wrong security. So:

- it reads `v1/` alone;
- and were a v2 tree copied under `v1/`, it would still refuse it, four ways:
  - `day.json` has `ssp_schema` 2: `unsupported manifest schema 2`, kind `schema`;
  - `SourceManifest` lacks `ids`;
  - `securities.bin` is missing from its `REQUIRED_ARTIFACTS`;
  - `grid.bin`'s version 2 fails its `opening` with `Error::Header`.

## Tests

Each is first seen failing on its assertion. The control named is how; say it in the commit body.

1. **`tests/unit/core/instrument/day_keys.rs`** (new):
   - `slots_follow_first_appearance`. Control: assign slots in key order.
   - `a_repeated_key_is_refused`, naming the key. Control: deduplicate silently.
   - `slot_and_key_answer_each_other` over every slot.
2. **`tests/unit/core/store/grid.rs`:**
   - `chain_slots_follow_the_axis_order`, on the NIFTY 2026-10-29 fixture day:
     - slot 0 is `IDX:NSE:NIFTY`, slot 1 `IDX:NSE:INDIAVIX`, and slots 2 on are the first axis's strikes in frame order, CE before PE;
     - a strike first met in a later axis takes the next free slot;
     - the key set equals, key for key, the golden registry's ids for that source-day (`tests/fixtures/registry/registry.v1.log`, read through the registry, which still exists).

     Control: assign slots in key order.
   - `matrix_slots_follow_the_header_rows`: the `stocks` and `index_fno` fixture days against `registry.v1.matrix.log`, stock futures spelled `SFUT:`. Control: spell them `FUT:`.
   - T9 freezes both comparisons as literal expected keys before it deletes the golden registries (T9 step 3.1).
3. **`tests/unit/core/store/keys_file.rs`** (new):
   - `keys_file_round_trips`: keys, lots (known and none), presence and `grid_sha256`.
   - `unparsable_key_text_is_refused` (`GridError::Key`), `repeated_key_text_is_refused`, `a_lot_flag_other_than_0_or_1_is_refused`, `trailing_bytes_are_refused`, `version_one_is_refused` (`Error::Header`).
   - `a_day_whose_segments_give_one_key_different_lots_is_not_transcoded` (refused with `LotSegmentsDisagree`, naming the key and date; control: keeping either lot lets it transcode).

   Control: skip the version check.
4. **`tests/unit/core/store/read.rs`:** `a_stored_matrix_day_gives_each_legs_lot_as_its_archive_day_does`: on the `stocks` and `index_fno` fixture days, `MatrixDay::lot_size(frame, row, leg)` of the stored day equals the archive day's for every frame, row and leg (the two `STOCKS` segments agree on the rows they share). And `an_archive_lot_that_differs_from_the_table_is_reported_and_never_preferred` (`tests/unit/core/backtest/matrix_hold.rs:95`), run store-backed, reports the same `lot_disagreement` as archive-backed. Control: write every lot with flag 0.
5. **`tests/unit/core/store/manifest.rs`:**
   - `a_schema_one_day_is_refused_by_name`: `Unsupported(1)`, kind `schema`. Control: let `schema` accept 1.
   - `slots_must_equal_the_key_table`.
6. **`tests/unit/core/store/previous_release.rs`** (new). It copies, frozen, the previous release's acceptance from the code at `ec13969b`: `schema == 1`, `ids` present, `securities.bin` in the files, `grid.bin` version 1. It transcodes the NIFTY fixture day with the new code and asserts that each frozen check refuses the v2 day, and that the v2 day sits under `v2/`. Control: set `STORE_SCHEMA` and `VERSION` back to 1 by hand, and see the schema and version checks pass.
7. **`tests/unit/core/store/catalog.rs` and `budget.rs`:**
   - `the_index_lives_in_v2`: a `v1/manifest.json` naming the date is ignored, and a publication writes `v2/manifest.json`.
   - `eviction_leaves_v1_alone`: a `v1/` tree survives `enforce(0)`.

   Control: spell the folder `v1`.
8. **The transcode, read and day-source tests** (`transcode.rs`, `transcode_matrix.rs`, `transcode_day.rs`, `read_chain.rs`, `read.rs`, `grid_sources.rs`, `day_source.rs` under `tests/unit/core/store/`) lose their registry arguments. Their round trips still assert that a stored day reads back the archive's `DayColumns` and `MatrixDay` value for value.
9. **`tests/unit/core/feed/read_store.rs`:**
   - `a_stored_v2_day_answers_as_the_archive`, for `IDX:NSE:NIFTY` and an ATM `OPT:NFO:NIFTY:…:CE` on the fixture day. Control: `members_of` answers `slot + 1`.
   - `a_key_the_stored_day_lacks_reads_the_archive`.
10. **`tests/unit/app/cli_store.rs` and `tests/integration/app/check_store.rs`:** `check store` runs without `--registry` and reports `slots`. Control: keep the flag required.
11. **B4's test that a store-backed run equals an archive-backed one but `data_source`** passes unchanged.

## Acceptance

- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass.
- A transcoded fixture day is `v2/<date>/<generation>/<source>/{grid.bin, ts_ms.col, keys.bin, *.col}`, with no `securities.bin`. Its `day.json` and `v2/manifest.json` say `ssp_schema` 2.
- `grep -rn registry crates/ssp-core/src/store | grep -v "registry::register::\(underlying_of\|source_of\)"` finds only:
  - `day_sources.rs`, `transcode_day.rs` and `catalog.rs:9` (`Registry`), the gates T6 replaces;
  - `catalog.rs:8`, `registry::candle_keys::is_candle_source`, which T6 moves to `scan/candles.rs`.

  The excluded imports of `registry::register::{underlying_of, source_of}` stay until T9 moves them (`read_chain.rs:9`, `publication_files.rs:6`, `day_source.rs:16`, `manifest_fs.rs:3`, `grid_file.rs:7`, `manifest.rs:5`, `source_grid.rs:11`, `day_sources.rs:2`): they name a source, not an id.
- Every stored-day read equals the archive's: tests 8, 9 and 11.
- A store-backed day gives each leg's header lot, and reports `lot_disagreement`, as its archive day does (test 4).
- The previous release's checks refuse a v2 day by name (test 6), and a v1 day is refused here as `Unsupported(1)` (test 5).
- Nothing under `<cache>/v1/` is read, changed or removed.

## Out of scope

- Which sources a day transcodes, and when a stored day is due: the scan records (T6).
- The feed's addresses, listing and `Instrument` type (T7).
- Keys in run files (T4).
- The clock's prefetch of store days (T10).
- Deleting `v1/` (the local session, by hand).
- The docs (T11): replay-store-plan §3, containers-and-deployment's "Measuring the store".

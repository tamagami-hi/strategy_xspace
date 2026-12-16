# E9 T3: the engine quotes and carries keys

**Task:** T3 of [E9](README.md). **Who:** the cloud agent. **Depends on:** T2 (`InstrumentKey`), T1 (the goldens). **Changes:** `crates/ssp-core` (view, sim, spec, backtest, archive/matrix, the `View` plumbing in exposure, smile, feed and the market tables) and the `View` plumbing in `crates/ssp-app`.

## How T3 and T4 split (KQ30)

- **The constraint:** T3 cannot drop the registry from a run altogether. The stored rows (`Fill`, `Trade`, `Event`) keep `security_id: u32` until T4. The only source of that number is the registry, and the Python worker's fixtures are the bytes Rust writes (`tests/integration/app/worker_files.rs:238`), so those rows can change only together with the worker, in T4.
- **What T3 does:** after T3, the engine *finds, quotes, compares and carries* every instrument by its `InstrumentKey`, built from the day's own fields. It meets the registry in one place: one temporary stamp, `registry/bridge.rs`, which turns a resolved key into the `u32` the stored rows still carry, until T4. So no stored byte changes in T3. The other registry reads left in run code only feed stored ids or SID-7's gates (`instruments()`, `fills_elsewhere`, the candle surveys), and go in T4 with them.
- **What T4 does:** it removes the bridge and every registry read in run code: `Rules.registry`, `DaySetup.registry`, `RunInput.registry`, `MinuteAsk.registry`, the candle gates, and `Unresolved::NoSecurityId`.
- **Why this way:**
  - Every commit builds and passes, and T3 changes no stored byte, so all of T1's goldens pass unchanged through T3. Any difference T3 makes is in `lot_disagreement` (KQ9) only.
  - There is no test-only map. A run-local numbering would be a second id scheme that T4 throws away.
- **The other side of the split:** joins over stored rows read what the rows hold, so they move in T4 with the rows: `backtest/purge.rs`, `metrics/unknowns/engine.rs`, `adjust/slippage.rs` with `charged_elsewhere`, the candle fills, and the manual book's id 0 (`ssp-app/src/replay/book_trades.rs:42`).

## The `Instrument` and `Contract` question (§9 Q15): decided

- **Kept:** `sim::quote::Contract`. Charges, settlement, sources and the equity product all match on it, in 23 files. It also carries what a key does not: whether an equity is intraday or delivery.
- **Added:** `Instrument` gains `key: InstrumentKey` beside it, and the contract is built *from* the key in one constructor, so the two never disagree.
- **The old gap closes:** `Contract::IndexOption` still has no index name (`sim/quote.rs:23-28`). The key names it, so the id is no longer the only thing that does.

## What exists

- **`Snapshot::security_id`** (`crates/ssp-core/src/view.rs:334-351`) builds a `registry::key::Key`, a heap `String` for a stock option, and hashes it into the registry.
  - `MatrixSnapshot::security_id` (`view/matrix.rs:90-118`) does the same for spots, futures and stocks.
  - Candle days reach the engine as `DayColumns` and `MatrixDay` (`candles/stock_matrix.rs:60`, `candles/stock_source.rs:261`, `candles/replay_day/build.rs:302`), so these two methods name their contracts too.
- **The registry in the view:**
  - `View` holds `ids: &'r Registry` (`view.rs:66-78`), copied into `Snapshot` (`:80-88`) and `MatrixSnapshot` (`view/matrix.rs:10-26`).
  - `View::new(days, ids)` (`view.rs:91`) has 19 callers in `src`: `smile.rs:191`, `:196`; `view/warmup.rs:91`; `exposure/day.rs:168`; `exposure/held_on/mod.rs:130`; `registry/minutes.rs:148`, `:178`; `registry/market.rs:163`; `backtest/day.rs:205`; `feed/chain.rs:123`; and in ssp-app `replay/candle_lines.rs:95`, `replay/iv.rs:60`, `replay/drive.rs:92`, `:95`, `:106`, `:110`, `:121`, `:125`, `replay/session/alerts.rs:50`.
  - `View<'…, D>` is written on 130 lines in 41 source files (`grep -rn "View<'" crates`), 117 of them as `View<'_, D>`.
- **`spot_id` and `vix_id`** (`view.rs:178-184`) are read only by tests.
- **The quote guard** compares ids: `sim/quote.rs:223-224` (chain) and `:364-365` (matrix).
- **`Instrument`** is `{ security_id: u32, contract: Contract }` (`sim/quote.rs:16-20`), made by `option` and `stock_option` (`:52-82`). Resolution builds it in `spec/contracts.rs:57-75` (futures), `:111-126` (options) and `:148-170` (equity).
- **`Unresolved::NoSecurityId`** (`spec/strike.rs:25`, `:41`): the strike filter `opens` also requires an id (`spec/strike.rs:235-238`).
- **Bars and breakouts:** `BarKey = (u32, BarTimeframe)` (`spec/watch.rs:17`), keyed by the id at `:94`, `:110`, `:215`. The breakout's spot uses `SPOT_KEY: u32 = 0` (`spec/breakout.rs:25`, `:241-253`) in the same key space.
- **The lot check** (`spec/entries.rs:195-215`) compares the table's lot with the registry's latest-ever `LOT_SIZE` attribute (`entries.rs:9`, `:201-203`).
  - The day's own lots are in each matrix segment's header (`archive/matrix/header.rs:10-23`).
  - `MatrixDay` keeps no lot today: `RowLegs` (`archive/matrix/day.rs:18-22`) is filled by `legs_of` (`archive/matrix/plan.rs:142-151`), and by `MatrixAssembly` for store, candle and exposure days (`archive/matrix/assembly.rs:40-46`), which have no header.
- **Plumbing that exists only for `View::new`:**
  - `smile.rs:187`;
  - `exposure/day.rs:161`, `exposure/held_on/mod.rs:53`, `:77`, `exposure/attribution.rs:61`, `:158`, `:342`;
  - `registry/market.rs:162`, `registry/minutes.rs:147`, `:177` (empty registries);
  - `feed/chain.rs:115`;
  - in ssp-app: `replay/candle_lines.rs:94`, `replay/iv.rs:51`.

## What to build

1. **The stamp,** `crates/ssp-core/src/registry/bridge.rs`, the one temporary bridge from a key to the stored `u32`:
   - `pub fn registry_key(key: &InstrumentKey) -> Option<Key>`:
     - `IDX:…:INDIAVIX` becomes `Key::IndiaVix`; any other `Idx` becomes `IndexSpot(Index { underlying, exchange: venue })`;
     - `Opt` becomes `IndexOption`, `Fut` `IndexFuture`, `Eq` `Stock`, `Sfut` `StockFuture { exchange: venue }`, and `Sopt` `StockOption`;
     - it returns `None` when `Underlying::from_name` refuses an index name.
   - `pub fn stored_id(registry: &Registry, key: &InstrumentKey) -> Option<u32>`: `registry_key(key)`, then `registry.id(..)`.
   - It lives in `registry/` and goes in T4 with its one caller.
2. **The day's keys,** `crates/ssp-core/src/instrument/of_day.rs`, with no registry:
   - `option_key(underlying: &str, expiry: Date, strike_paise: i64, side: ChainSide) -> Result<InstrumentKey, KeyError>`: `Opt` on the derivatives segment of `exchange_of(Index, name)` when the classifier holds the name as an index, otherwise `Sopt` on the derivatives segment of `exchange_of(Stock, name)`.
   - `future_key(underlying: &str, expiry: Date, kind: MatrixKind, stocks_futures: Option<crate::exchange::Exchange>) -> Result<InstrumentKey, KeyError>`:
     - `IndexFno`: `Fut` on the index's segment. A name the classifier does not hold is `KindMismatch { name, kind: Fut, index: false }`: T2's variant carries the symbol and the kind given, not a built key, so the unclassified name is named.
     - `Stocks`: `Sfut` on the derivatives segment of `stocks_futures`, or of the stocks' exchange when that is `None`. This is today's rule (`view/matrix.rs:106-114`).
   - `spot_key(underlying: &str, kind: MatrixKind) -> Result<InstrumentKey, KeyError>`: `Idx` on the index's venue for `IndexFno`, `Eq` on the stocks' exchange for `Stocks`.
3. **The view without the registry:**
   - Remove `ids` from `View`, `Snapshot` and `MatrixSnapshot`, and the now unused lifetime: `View<'r, D>` becomes `View<D>`, and every `View<'_, D>` becomes `View<D>`.
   - `View::new(days: D) -> Self`.
   - Delete `spot_id`, `vix_id`, `Snapshot::security_id` and `MatrixSnapshot::security_id`.
   - Add `Snapshot::key(&self, side: Side, position: usize) -> Result<InstrumentKey, KeyError>` (`option_key` over `day.underlying()`, `expiry_date()` and `strikes()[position]`).
   - Add `MatrixSnapshot::key(&self, row: usize, leg: Leg) -> Option<Result<InstrumentKey, KeyError>>`: `None` when `!has_leg(row, leg)`; otherwise `spot_key` for `Leg::Spot`, or `future_key` with the leg's expiry and `day.futures_exchange()`.
   - Neither allocates.
   - `View.index` and `Snapshot.index` (`view.rs:70`, `:84`) lose their last readers with `spot_id` and `security_id`, so they go, with the `registry::key` imports of `view.rs:23-24` and `view/matrix.rs:6-7`.
   - `MatrixSnapshot::futures_exchange` (`view/matrix.rs:32-36`) calls `Key::stocks_exchange`. Move that function, unchanged, to `instrument::of_day::stocks_exchange(symbol: &str) -> crate::exchange::Exchange`, and call it there and from `future_key`.
   - Every caller listed under "What exists" drops the argument. A field or parameter whose only use was `View::new` is removed (rule 15).
4. **`Instrument`** becomes `{ security_id: u32, key: InstrumentKey, contract: Contract }`. Replace `option` and `stock_option` by `pub fn new(security_id: u32, key: InstrumentKey, intraday: bool) -> Option<Instrument>`:
   - `Opt` and `Sopt` give `IndexOption` or `StockOption` (option type from the side, strike and expiry from the key);
   - `Fut` gives `IndexFuture { symbol: name }`, and `Sfut` gives `StockFuture { symbol, expiry, exchange: venue }`;
   - `Eq` gives `EquityIntraday` or `EquityDelivery` by `intraday`;
   - `Idx` gives `None`, because no leg trades an index spot.
5. **The quote guard is a key compare** (KQ6): `snapshot.key(side, position) != Ok(instrument.key)` at `sim/quote.rs:224`, and `snapshot.key(row, leg) != Some(Ok(instrument.key))` at `:365`. A carried position is quoted next day only where that day's key at its strike equals its own.
6. **Resolution** (`spec/contracts.rs`):
   - Each branch builds the key from its snapshot. A `KeyError` becomes `Unresolved::Key(error)`, a new variant whose `name()` is `error.code()`.
   - Then `Instrument::new(id, key, intraday)`, where `id` is `bridge::stored_id(&self.rules.registry, &key)`, and `Unresolved::NoSecurityId` when it is `None`. This one call is the engine's only use of the registry (KQ30).
   - On a day that passed today's registration gate it cannot fire (KQ7).
7. **The strike filter** `opens` (`spec/strike.rs:235-238`) keeps only its OI condition. Every listed strike has a key (KQ7).
8. **The lot check reads the day's header** (KQ9):
   - **Storing the lots:** `RowLegs` gains `spot_lot: Option<u32>` and `future_lots: [Option<u32>; MAX_FUTURES]`, filled by `legs_of` from the header row: a stock's `lot_size`, and each future's `lot_size`. `MatrixAssembly` leaves them `None`; T5 gives it a store day's lots.
   - **Reading them:** add `MatrixDay::lot_size(frame, row, leg) -> Option<u32>`, read from the frame's own segment as `expiry` is, and `MatrixSnapshot::lot_size(row, leg)`.
   - **Carrying them:** `Found` (`spec/contracts.rs:18`) becomes `(Resolved, Lot, Option<i64>, Option<u32>)`. The last element is the header lot of the future or equity resolved, `None` for an option.
   - **Comparing:** `adopt` (`spec/entries.rs:195-215`) compares that lot and drops the registry read and the `LOT_SIZE` import.
   - **Unknown is not a disagreement:** a day with no header lot (candle, exposure, and store-backed until T5) emits no `lot_disagreement` (rule 5).
   - `MatrixDay::heap_bytes` (`archive/matrix/day.rs:174`) counts the larger `RowLegs` through `size_of`, as `tests/unit/core/archive/matrix/plan.rs:35` expects.
   - **Store days, from T3 to T5:** today a store-backed day reports the registry's lot. From T3 it reports none, until T5's store v2 keeps each matrix key's header lot, so a store-backed day reports as its archive day does. Say this in the commit body.
9. **Bars and breakouts by key:**
   - In `spec/watch.rs`, `pub(super) enum BarSource { Spot, Contract(InstrumentKey) }` and `type BarKey = (BarSource, BarTimeframe)`.
   - `:94`, `:110` and `:215` use `BarSource::Contract(instrument.key)`, and `closes_of` (`:120-127`) takes `key: BarSource`.
   - In `spec/breakout.rs`, delete `SPOT_KEY` (`:25`). `feed_series` (`:241-253`) returns `(PriceSeries, BarSource)`, `BarSource::Spot` for the spot. A spot can no longer share a key with a contract.
10. **Not in T3:** the manual book. Its legs keep `Option<u32>` from the registry (`ssp-app/src/replay/manual.rs:221-241`) until T4 gives every manual leg a key (KQ10). T4 removes the id-0 path at `book_trades.rs:42`, and margin reads the key. Its refusals stay as they are: an order on a contract the day does not hold is `not_in_day`, now and after T4.

## Tests

Prove each one by breaking the code by hand, since a new method first fails to compile (rule 12). Name each control in the commit body.

| test | file | the failing control |
|---|---|---|
| `a_snapshot_names_each_strike_by_its_days_key`: the NIFTY fixture day gives `OPT:NFO:NIFTY:<expiry>:<strike>:CE` and `…:PE`, and the SENSEX day (`SENSEX_DAY`) gives `OPT:BFO:SENSEX:…` | `tests/unit/core/view.rs` | Map `Call` to `Pe` in `option_key`. |
| `a_snapshot_of_a_sixteen_letter_underlying_is_out_of_range_naming_name`: a day built with `archive::chain::assembly::DayAssembly` (as `store/read_chain.rs:41` does) under a 16-letter name | `tests/unit/core/view.rs` | Truncate the name to 15 bytes in `option_key`. |
| `futures_by_slot_and_by_expiry_and_each_spot_by_their_keys`: replaces `futures_by_slot_and_by_expiry_and_each_spot_under_b3_s_ids` (`tests/unit/core/view/matrix.rs:113`). It expects `IDX:NSE:NIFTY`, `FUT:NFO:NIFTY:…`, `IDX:BSE:SENSEX`, `EQ:NSE:M&M`, `SFUT:NFO:…`, and `SFUT:BFO:…` after `with_futures_exchange(Bse)`. An absent slot gives `None`. | `tests/unit/core/view/matrix.rs` | Return `spot_key` for a future leg. |
| `a_quote_whose_key_names_another_index_is_unknown_even_when_its_id_expiry_strike_and_side_match`: replaces `a_quote_with_the_wrong_security_id_is_unknown_…` (`tests/unit/core/sim/quote.rs:68`), with an `Instrument` keyed `OPT:NFO:BANKNIFTY` at the NIFTY day's strike, carrying the NIFTY id | `tests/unit/core/sim/quote.rs` | Drop the key compare at `quote.rs:224`. |
| `a_stock_future_keyed_on_the_other_exchange_is_not_quoted` | `tests/unit/core/sim/quote_matrix.rs` | Drop the key compare at `quote.rs:365`. |
| `an_instrument_s_contract_is_built_from_its_key`: each kind, and `Idx` gives `None` | `tests/unit/core/sim/quote.rs` | Swap `Ce` and `Pe` in `Instrument::new`. |
| `a_premium_rule_takes_the_nearest_strike_the_day_lists`: replaces `a_premium_rule_takes_the_next_strike_when_the_nearest_has_no_security_id` (`tests/unit/core/spec/strike_traded.rs:207`). `chain_of` (`:94`) loses its `unregistered` list. The decision (SID-8, KQ7) changes what this test asserts; say so in the commit. | `tests/unit/core/spec/strike_traded.rs` | Restore the old filter. |
| `a_matrix_day_gives_each_legs_lot_from_its_frames_own_header`: values from `tests/fixtures/manifest.json`'s header rows for `matrix/INDICES_FnO/2026-10-29.bin.zst` and both `STOCKS` segments. A segment that differs is asserted per frame. An index spot has no lot. | `tests/unit/core/archive/matrix/day.rs` | Return the spot lot for a future. |
| `an_assembled_matrix_day_has_no_header_lot` | `tests/unit/core/archive/matrix/day.rs` | Give `MatrixAssembly` a lot of 1. |
| `an_archive_lot_that_differs_from_the_table_is_reported_and_never_preferred` (`tests/unit/core/backtest/matrix_hold.rs:95`), unchanged, now passing on the header's 65 | | Read the table's lot as the archive's. |
| `every_fixture_key_maps_to_the_registry_key_spelled_the_same`: for each line of `tests/fixtures/keys/fixture_keys.txt`, `registry_key(&parse(line))` gives a `Key` whose `key_text` is that line, and `stored_id` over its golden registry gives that key's id | `tests/unit/core/registry/bridge.rs` | Map `Sfut` to `IndexFuture`. |
| T1's sixteen goldens, unchanged | `tests/unit/core/backtest/golden*.rs` | Run `cargo test --locked -p ssp-core golden -- --nocapture` and copy any `lot_disagreement differs` block into the commit body. |

Tests that assert ids through the view change to keys, or build `Instrument::new`:
- `tests/unit/core/view.rs:185-231`, which asserts `spot_id` and `vix_id`;
- the 18 `Instrument::option` and `Instrument::stock_option` calls under `tests/unit/core/` (`sim/`, `costs/ticks.rs`, `backtest/holds/gaps.rs`), and the `Instrument { … }` literals in `tests/unit/core/sim/`;
- the `View::new` calls in 107 test lines.

The breakout and bar tests (`tests/unit/core/backtest/breakout.rs`, `ohlc_bars.rs`) and the goldens guard step 9's refactor unchanged.

## Acceptance

- `grep -rn "Registry\|registry::table\|registry::key" crates/ssp-core/src/view.rs crates/ssp-core/src/view crates/ssp-core/src/sim` prints nothing. `view/wave_pricing.rs:5` still imports `registry::minutes::Pricing`; the market tables leave `registry/` in T6 or T9.
- In `crates/ssp-core/src/spec`, `grep -rn "Registry\|registry::table\|registry::key\|registry::attributes\|registry::bridge"` prints only `strategy.rs`'s import and `registry` field, and `contracts.rs`'s `registry::bridge` import. `self.rules.registry` is read only at `contracts.rs`'s one call of `bridge::stored_id`.
- `View::new` takes one argument everywhere, and no `security_id(` method remains on `Snapshot` or `MatrixSnapshot`.
- No `String` is built on a quote check: `Snapshot::key` and `MatrixSnapshot::key` allocate nothing.
- `SPOT_KEY` is gone, and `BarKey` holds `BarSource`.
- T1's goldens pass. Any `lot_disagreement` difference is listed in the commit body; none is expected, since each fixture header equals the registry's attribute.
- `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings` and `cargo test --locked` pass. `python/` and `ui/` are untouched, and every source file is under 400 lines.

## Out of scope

- **T4:** the stored `security_id` and the stamp `registry/bridge.rs`, purge, unknowns, `charged_elsewhere` read from the key, dropping `instruments.json`, candle fills, the candle gates (`backtest/candle.rs:245-290`, `candle_stock.rs:252-277`), the manual book, `NoSecurityId`, and the JSON the app sends.
- **Later tasks:**
  - the store's grids, and a store day's header lots (T5);
  - the catalogue, the scan gates and the replay routes' `awaiting_registration` (T6);
  - the feed's registry (T7; `feed/chain.rs` only loses its `View::new` argument here);
  - the API and the dashboard (T8);
  - deleting `registry/` (T9);
  - the docs (T11).

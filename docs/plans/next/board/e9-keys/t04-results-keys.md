# E9 T4: fills, trades, events and views store `key`; `ssp_schema` 2

**Task:** T4 of [E9](README.md). **Who:** the cloud agent. **Depends on:** T3, and T2 and T1 through it. **Changes:** `crates/ssp-core` (results, sim, spec, backtest, adjust, metrics), `crates/ssp-app` (results readers, adjustments, `check run`, jobs, replay, JSON), `python/ssp_worker`, and their tests and fixtures. This is the second half of KQ30's split (T3): rows, writers, readers, `ssp_schema` 2 and the worker's schemas change together, and T3's temporary stamp `registry/bridge.rs` goes with every registry read in run code.

## What exists

- **The stored id:**
  - `Fill.security_id: u32` (`crates/ssp-core/src/results/fills.rs:139`; column `:185`, written `:219`, read `:256-285`);
  - `Trade.security_id: u32` (`results/trades.rs:43`; `:76`, `:112`, `:142-199`), which the view's trades repeat (`results/view.rs:32-35`);
  - `Event.security_id: Option<u32>` (`results/events.rs:15`; `:26`, `:37`, `:43-58`).
- **One version for every table:**
  - `SSP_SCHEMA = 1` (`results/mod.rs:23`) is stamped and checked exactly by `write_table` and `read_table` (`results/table.rs:30-78`), and by `write_json` and `read_json` (`results/json.rs:9-31`).
  - **The trap:** the market tables use the same functions: `registry/market.rs:251`, `:262`; `registry/minutes.rs:253`, `:262`, `:268`, `:274`; the worker's market read at `python/ssp_worker/inputs.py:335`. REL-5 keeps the market tables on disk at version 1. A blanket "accept 2 only" would make them unreadable after the upgrade.
- **Where the stamp and the id are still read** after T3:
  - the stamp `registry/bridge.rs` (`stored_id`, `registry_key`), called once in `spec/contracts.rs`, with `Unresolved::NoSecurityId` (`spec/strike.rs:25`, `:41`);
  - `Rules.registry` (`spec/strategy.rs:54`), `DaySetup.registry` (`backtest/day.rs:48`, `:183`), `RunInput.registry` (`backtest/input.rs:148`), `runner.rs:227`, and `MinuteAsk.registry` (`backtest/candle_replay.rs:31`, read at `:110`, `:131`).
- **The SID-7 candle gates,** which leave a candle day out unless the registry holds every contract:
  - `backtest/candle.rs:146-166` (`survey`), `:245-270` (`unregistered`), `:272-290` (`missing_ids`), the import at `:15`, and their tests `tests/unit/core/backtest/candle_ids.rs` (wired at `candle.rs:294`);
  - `candle_stock.rs:192-214`, `:231-277`;
  - callers at `candle_stock.rs:74`, `hybrid_days.rs:135`, `hybrid_stock.rs:26` and `candle_run.rs:292`;
  - `LeftOut::unregistered` and `UNREGISTERED` (`backtest/input.rs:170-187`).
- **Writers of the id:** `sim/record.rs:80`, `:126`, `:172`; `sim/book.rs:367`; `sim/carry.rs:42`, `:115`, `:150`; `sim/seen.rs:84`; `spec/strategy.rs:367-369`; `backtest/day.rs:81` (`Held`) and `day_reads.rs:52`. Events that name none: `backtest/run.rs:138`, `carry.rs:33`, `expressions.rs:244`, `source_switch.rs:41`, `walk.rs:83` and `candle_bars.rs:99`.
- **Joins by id:**
  - `backtest/purge.rs:20-35`;
  - `metrics/unknowns/engine.rs:32`, `:35`;
  - `backtest/candle_fills.rs:25`, `:95`, `:106`, `:121`, `:132`, and `:142-150`, which looks the key up from the id;
  - `candle_fills_stock.rs:25`, `:59-67`;
  - `adjust/slippage.rs:99-102`, keyed through `adjust/view.rs:42`.
  - `metrics/slippage.rs:80`, `:256` shows the id.
- **`instruments.json`:**
  - `{id, key}` records, written only by candle runs (`backtest/record.rs:154-163`, `:214-238`, `candle_run.rs:153-154`);
  - read for one thing, `charged_elsewhere` (the stock futures charged on another exchange than the run's), by `ssp-app/src/http/adjustments/compute.rs:150-155` and `check_run_files.rs:43`, `:64-67`, and treated as optional (`record.rs:175-191`).
  - A per-second run computes `charged_elsewhere` from the registry instead (`backtest/run.rs:211`, `record.rs:194-212`, `replay/ended.rs:46`), so its later adjustments lose it (§9 Q28).
  - `Run.charged_elsewhere: BTreeMap<u32, Exchange>` (`adjust/view.rs:42`) is read by `Run::charged_on` (`adjust/slippage.rs:99-102`). Tests read the file at `ohlc_stocks.rs:82-88`, `ohlc_files.rs:51`, `:121`, `:187` and `ohlc_entries.rs:31`, and six test files build `charged_elsewhere: Default::default()`.
- **ssp-app:**
  - the JSON fields `security_id` at `http/rows.rs:40`, `:78`, `:166`, at `replay/attached.rs:122`, `:134`, `:148`, `:165`, and at `replay/book_view.rs:35`, `:149`, `:171`, `:187`;
  - the manual book's `Option<u32>` (`replay/book.rs:67`, `:108`, `:243`; `replay/manual.rs:88`, `:156-163`, `:221-241`; `manual/order.rs:87`; `manual/import.rs:66`), with id 0 for "none" at `replay/book_trades.rs:42`;
  - `replay/ended.rs:34`, `:46`, `:179`, `:183`;
  - the run plumbing: `check_run.rs:41`, `:147`, `:156-160`, `:239`; `jobs/builder_work.rs:27`, `:37`, `:69-77`, `:117-137`; `jobs/builder.rs:181-184`; `jobs/sweep_source.rs:28`, `:55-89`; `jobs/sweep.rs:154`;
  - the replay plumbing: `replay.rs:212`, `:311`, `:341`; `replay/session.rs:65`; `replay/drive.rs:58`, `:81`, `:98`, `:113`, `:129`; `replay/attach.rs:263`, `:304`; `replay/attached.rs:71`, `:183-186`, `:204-210`, `:265`; `replay/attach_candles.rs:132`, `:147`; `replay/attach_stock.rs:15`, `:25` (`StockOpening.registry`, read at `:62` and `:92`);
  - `replay/futures.rs:138-151`: `stock_future` returns the registry's `Key`, called from `replay/manual.rs:232`. It returns an `InstrumentKey` from T3's `future_key` (step 8).
- **The worker:**
  - `SSP_SCHEMA = 1` (`python/ssp_worker/inputs.py:10`);
  - `TRADES` with `security_id` (`inputs.py:46-75`), `EVENT_LOG` (`event_log_inputs.py:9-16`), and the version checks at `inputs.py:253-258`, `:265-275`, `:282-296` and `fills_inputs.py:28-35`;
  - its own outputs at `report.py:78`, `:82`, `:129`;
  - the join `analyses/decisions/adjusted.py:34-44` by (leg, `security_id`, date).
- **Committed files that a reader must accept today:**
  - **Old-format runs:** `tests/fixtures/examples/before-positions/` is a stored ssp_schema 1 run, read by `tests/unit/core/metrics/stored.rs:89`, `tests/unit/core/backtest/cross_gaps.rs:63` and `tests/integration/app/positions.rs:95`.
  - **The worker's fixtures:** `tests/python/fixtures/results/` is the bytes Rust writes (`tests/integration/app/worker_files.rs:238`, rewritten with `SSP_WRITE_WORKER_FIXTURES=1`).
  - **The metrics digests:** `tests/python/fixtures/metrics/manifest.json` holds digests of `crates/ssp-core/src/metrics/**` and of those view files (`generate/regenerate.py:16-27`), checked by `tests/python/ssp_worker/test_rust_agreement.py`. `generate/src/main.rs:55` builds a `Trade` with `security_id: 0`.

## What to build

1. **Versions:**
   - **The constants:** `SSP_SCHEMA = 2` in `results/mod.rs`, and `pub const MARKET_SCHEMA: u32 = 1` in `results/table.rs`.
   - **The trait:** `Table` gains `const SCHEMA: u32 = SSP_SCHEMA;`, and `write_table`/`read_table` stamp and check `T::SCHEMA`. `MarketRow` (`registry/market.rs`) and `MinuteRow` (`registry/minutes.rs`) set `const SCHEMA: u32 = MARKET_SCHEMA`, so the kept market tables stay readable.
   - **The errors:** `ResultsError::UnknownSchema { found: String, expected: u32 }` says "the file is ssp_schema {found}; this release reads {expected}", and `Columns` names the expected version.
   - **JSON:** run JSON keeps `SSP_SCHEMA`, now 2.
2. **The rows:**
   - `Fill.key: InstrumentKey` and `Trade.key: InstrumentKey` replace `security_id` at the same column position, as `field("key", DataType::Utf8, false)`. `Event.key: Option<InstrumentKey>` is nullable. `ViewTrade` follows `Trade`.
   - **Writing:** `key.to_string()`. Parquet dictionary-encodes the column itself (KQ8).
   - **Reading:** `InstrumentKey::parse`. A text that fails is `ResultsError::Value { column: "key", value }`.
3. **The engine's identity:**
   - `Instrument` becomes `{ key, contract }`, with `Instrument::new(key, intraday) -> Option<Instrument>`.
   - Every writer listed above sets `key`. `Held` (`backtest/day.rs:78-87`) holds `key`.
4. **The registry leaves the run:**
   - Delete the stamp `registry/bridge.rs` (`stored_id`, `registry_key`) with its test and its call in `contracts.rs`, and `Unresolved::NoSecurityId` with its name `no_security_id`. (T6a makes the file again for one temporary function, `still_register`, which T9 deletes.)
   - Delete the fields `Rules.registry`, `DaySetup.registry`, `RunInput.registry` and `MinuteAsk.registry`.
   - Delete the SID-7 gates: `candle.rs` `unregistered` and `missing_ids` with their import; `candle_stock.rs` `option_keys` and `unregistered`; `LeftOut::unregistered`, `UNREGISTERED`, and the registry argument of `survey` and `stock_survey` at their six callers.
   - Delete `tests/unit/core/backtest/candle_ids.rs`. SID-8 replaces SID-7: registration assigns no ids, so no day waits for one. Say so in the commit.
   - In `backtest/candle_refusals.rs:78-81`, the futures clause always reads "its futures can". The BSE key the previous release could not read (G2) is now `SFUT:BFO` (SID-9, KQ4).
5. **Joins by key:**
   - `purge.rs:25-29` joins (leg, key).
   - `metrics/unknowns/engine.rs:32`, `:35` use a `BTreeSet<InstrumentKey>`.
   - `candle_fills.rs`: `Decided = (u16, InstrumentKey, i64)`, and `candle_of` reads the strike and side from `fill.key` and drops its `registry` parameter (`:34`, `:142`). `candle_fills_stock.rs` matches `fill.key.kind()` the same way.
   - `metrics/slippage.rs` `WorstFill.key: String`, the key's text.
   - `candle_fills.json`'s format is unchanged but its version (2).
6. **`instruments.json` is dropped** (README, `ssp_schema` 2). Everything it held is in the stored keys:
   - **`charged_elsewhere` comes from the key.** `Run.charged_elsewhere` (`adjust/view.rs:42`) goes. `Run::charged_on(fill)` (`adjust/slippage.rs:99-102`) reads `fill.key`: an `Sfut` key whose venue differs from the run's exchange is charged on its own venue. The run's exchange is its stock's `EQ` key's, so `SFUT:BFO:INFY:…` against `EQ:NSE:INFY` is charged on BSE. Every other fill is charged on the run's exchange.
   - **Gone:** `Instruments`, `InstrumentRecord`, `INSTRUMENTS_FILE`, `instruments()` and `fills_elsewhere` (`record.rs:154-238`), and `candle_run.rs:153-154`'s write. No run, data mode, hold-out or trial writes the file.
   - **Its builders** stop building the map: `backtest/run.rs:211`, `replay/ended.rs:46`, `compute.rs:150-155` and `check_run_files.rs:43`, `:64-67`. The six tests that build `charged_elsewhere: Default::default()` drop the field.
   - This closes §9 Q28 for every run: an adjustment of a per-second run charges its BSE future on BSE, read from its fills.
7. **ssp-app:**
   - **Readers:** `compute.rs:150-155` and `check_run_files.rs:43`, `:64-67` read no `instruments.json` (step 6).
   - **JSON:** the fields at the ssp-app lines listed under "What exists" become `"key": <text>`. An event's key is null when the event names no instrument; a fill's, a trade's, a position's and a manual leg's never is. The dashboard's types follow in T8; until then Vitest reads its own fixtures, and the journeys run locally after T8.
   - **Run and replay plumbing** stops passing a registry. A field whose last reader goes is removed (rule 15).
     - `Given.registry` and `registry_of` (`check_run.rs:41`, `:147`, `:156-163`) stay for one reader only, `check_run_source.rs:88-102`'s `archive_catalogue` (`Inputs.registry`, `:97`), until T6b builds that catalogue from a scan. Remove their other use, `RunInput.registry` (`check_run.rs:239`). The `--registry` flag stays, still checked and reported, until T9.
     - The jobs' "the registry is not read" checks (`builder_work.rs:69-72`, `builder.rs:181-184`) go with the field.
     - A registry still read for something else (catalogue gates, `check run`'s catalogue, transcode, the replay routes, `http/replays.rs`'s IV names) stays for T5 to T8.
8. **The manual book** (KQ10, as corrected on 2026-12-15). T8 does not change it again; it only adds the book's `instrument` JSON fields.
   - `Leg.key` and `Order.key` become `InstrumentKey`, no longer optional (`book.rs:67`, `:108`, `:243`; `manual/order.rs:87`; `manual/import.rs:66`).
   - `Manual::key_of(&self, instrument: &Instrument) -> Result<InstrumentKey, KeyError>` replaces `security_of` (`manual.rs:221-241`). It uses T3's `option_key` and `future_key` over the replay's underlying and its future tape's exchange: an index's option `OPT:…`, an index's future `FUT:…`, a stock tape's future `SFUT:<NFO|BFO>:<symbol>:<expiry>` (the rule `replay/futures.rs:138-151` uses).
   - **Today's checks stay first.** An order on a contract the day does not hold is refused as now: `not_in_day` (`replay/manual.rs:95-107`, `replay/refusal.rs:41`, `:186-187`), or `OtherExpiry`/`OtherFutures`. So are `no_price` and the rest. Only an order that passes them is keyed.
   - A `KeyError` refuses the order as `422 order_refused`, with the error's code.
   - `Manual` holds no registry. `book_trades.rs:42` sets `key: leg.key`, so the id-0 path for a leg the registry lacked is gone, and margin reads the key.
9. **The worker:**
   - **The constants:** `SSP_SCHEMA = 2` and `MARKET_SCHEMA = 1` (`inputs.py`).
   - **The checks:** `parse_table(path, data, columns, schema=SSP_SCHEMA)`, with the market read at `inputs.py:335` passing `MARKET_SCHEMA`. Each refusal names the version it reads.
   - **The schemas:** `("key", pa.string())` in place of `security_id` in `TRADES` (`:49`) and `EVENT_LOG` (`event_log_inputs.py:14`).
   - **The join:** `adjusted.py:40` compares `leg["key"] == event["key"]`.
   - The worker refuses version 1 (KQ19).
10. **Fixtures, in this order:**
    - **a.** Update the row builders: `tests/integration/support/worker_rows.rs:36`, `:99`, `:312`, `:320` and `run_folder.rs:51`, `:82`, `:166` (any valid keys, a distinct key where the old test used a distinct id), and `tests/python/fixtures/metrics/generate/src/main.rs:55` (for example `FUT:NFO:NIFTY:2026-11-24`).
    - **b.** `SSP_WRITE_WORKER_FIXTURES=1 cargo test --locked --test app worker_files`.
    - **c.** `python3 tests/python/fixtures/metrics/generate/regenerate.py`.
    - **d.** Update `tests/python/ssp_worker/builders.py`, `test_inputs.py`, `analyses/test_decisions_triggers.py`, `analyses/test_decisions_holding.py` and `tests/python/fixtures/results/values.json`, if the rewrite in step b did not.
    - **e.** The other fixtures and tests that stamp or expect `ssp_schema` 1 on a run file. Each moves to 2:
      - the Python tests: `test_margin_inputs.py`, `test_metrics_inputs.py`, `test_compare_job.py`, `test_positions.py`, `test_entry_iv_inputs.py`, `test_view_records.py`, `test_fills_inputs.py`, `conftest.py:170` (`write_job`), `test_sweep_job.py`, `test_held_on_inputs.py`, `analyses/test_cpcv_paths.py`, `test_equity_inputs.py`, `test_event_log_inputs.py`, `test_child.py:73` (the worker's own table), `analyses/test_pbo.py`, `analyses/test_pbo_note.py`, `test_session_inputs.py` and `test_sweep_inputs.py`, under `tests/python/ssp_worker/`;
      - **`builders.py:366` stays at 1:** `write_market` builds a market table (`MARKET_SCHEMA`);
      - `grep -rln ssp_schema tests/python` also lists `analyses/test_attribution.py:314-316`, `analyses/test_margin_files.py:73-75`, `analyses/test_smile.py:202`, `:209`, `test_supervisor.py:61`, `:146`, `:165` and `test_rust_validation_tables.py:22`: check each against the version its file is read at, and name the ones you change in the commit body;
      - `tests/python/fixtures/smile/smile.parquet`, rewritten by `SSP_WRITE_WORKER_FIXTURES=1 cargo test --locked -p ssp-core the_rows_the_worker_s_tests_read_are_what_this_crate_writes` (`tests/unit/core/smile_part.rs:20`, `:321-324`).
11. **The ssp_schema 1 run** in `tests/fixtures/examples/before-positions/` stays, as the sample a reader refuses. Three tests assert that the previous release's runs read, which REL-5 voids for this release (rule 9 suspended once). Replace them with the refusal test below, and say so in the commit:
    - `tests/unit/core/metrics/stored.rs::a_run_the_release_before_positions_kept_reads_by_position_as_a_run_made_now_writes`;
    - `tests/unit/core/backtest/cross_gaps.rs::a_run_record_written_before_the_list_reads_with_none`;
    - `tests/integration/app/positions.rs::a_run_the_release_before_positions_kept_is_read_by_position_without_a_rerun`.

    Three more compare a file written now with a kept version-1 JSON file (`include_str!` of `tests/fixtures/examples/metrics/`). Replace each, as above, by one test that its kept file, read through `read_json`, is refused by name (`UnknownSchema { found: "1", expected: 2 }`), and keep the files as the samples:
    - `tests/unit/core/backtest/benchmark.rs:78-86`, `a_kept_run_json_reads_with_no_benchmark_and_writes_back_byte_for_byte` (`kept-run.json`);
    - `tests/unit/core/metrics/full.rs:108-118`, `with_no_benchmark_metrics_json_is_the_kept_file_byte_for_byte_but_for_the_new_keys` (`kept-metrics.json`);
    - `tests/unit/core/backtest/positions.rs:18-50`, `a_single_leg_run_writes_the_previous_release_s_metrics_but_for_the_two_new_keys` (`single-leg-run-metrics.json`).
12. **T1's harness:** drop `ids` from `of_folder` and `of_rows`, the `security_id` branch, and `of_folder`'s `instruments.json` check. The `instruments` member is still worked from `fills` and `events`, so the goldens' files do not change.

## Tests

| test | file | the failing control |
|---|---|---|
| `a_fill_trade_and_event_key_is_written_as_text_and_read_back`, with `SOPT:NFO:M&M:2026-12-29:350000:CE` and a null event key | `tests/unit/core/results/fills.rs` (and `trades.rs`, `events.rs`) | Write `"key"` from a different key by hand. |
| `a_run_file_at_ssp_schema_1_is_refused_naming_its_version`, with `before-positions/fills.parquet`, expecting `UnknownSchema { found: "1", expected: 2 }`, and `run.json` through `read_json` | `tests/unit/core/results/table.rs` | Set `SSP_SCHEMA` back to 1. |
| `the_market_tables_keep_ssp_schema_1`: a `MarketRow` and a `MinuteRow` written and read, with the file's metadata `"1"` | `tests/unit/core/results/table.rs` | Drop `MarketRow`'s `SCHEMA`. |
| `a_stock_future_on_bfo_is_charged_on_bse_from_its_key`: `Run::charged_on` gives BSE for a fill keyed `SFUT:BFO:INFY:2026-11-26` in a run on NSE, and the run's exchange for `SFUT:NFO:…`, `EQ:NSE:INFY` and an `OPT:BFO:SENSEX:…` fill in a SENSEX run | `tests/unit/core/adjust/slippage.rs` | Make `charged_on` return the run's exchange for every fill. |
| `a_stock_s_future_on_bse_fills_under_its_bse_key_and_pays_bse_s_charges` (`ohlc_stocks.rs:48`): it read `instruments.json` (`:82-88`); now its fills name `SFUT:BFO:INFY:2026-11-26`, they pay BSE's charges, and the folder holds no `instruments.json` | `tests/unit/core/backtest/ohlc_stocks.rs` | The same control. |
| `an_adjustment_charges_a_bse_stock_future_on_bse_from_its_key`: compute over a per-second run folder (`run_folder.rs`) holding an `SFUT:BFO` fill and no `instruments.json` charges that fill with BSE's rows | `tests/integration/app/adjustments_lost.rs` | The same control. |
| `fills_carry_the_registrys_ids_and_instruments_json_spells_each` (`:51`) becomes `fills_carry_their_keys`; `an_old_ohlc_runs_instruments_json_with_its_own_ids_still_reads` (`:121`) is deleted; `a_per_second_run_writes_no_candle_keys_and_no_instruments` (`:177`) holds for a candle run too; `ohlc_entries.rs:31` reads `fill.key` | `tests/unit/core/backtest/ohlc_files.rs`, `ohlc_entries.rs` | Write the file in `write_run` by hand, and see `:187` fail. |
| `a_stock_future_trades_on_a_day_no_registry_has_seen`: replaces `ohlc_stocks.rs::a_stock_future_with_no_registered_id_leaves_its_day_out_naming_the_contract`. The day trades, and its fills name `SFUT:BFO:INFY:2026-11-26`. SID-8 changes the assertion. | `tests/unit/core/backtest/ohlc_stocks.rs` | Restore the gate. |
| `a_btst_exit_purges_by_leg_and_key`: two legs share a leg number on different keys | `tests/unit/core/backtest/purge.rs` | Join by leg alone. |
| `an_open_trade_s_engine_cause_reads_events_of_its_own_key` | `tests/unit/core/metrics/unknowns/causes.rs` | Drop the key filter. |
| `a_manual_leg_carries_its_key_into_the_book_s_trades`: a sold ATM CE's leg, its book trade and its margin row all name `OPT:NFO:NIFTY:…:CE`, and an order off the day's strikes is still `not_in_day` | `tests/unit/app/replay/manual.rs` | Give `book_trades` a fixed key. |
| `every_placed_leg_carries_its_key`: an index option, an index future and a stock future, each leg's key the expected text | `tests/unit/app/replay/manual.rs` | At HEAD a leg the registry lacks has `security_id: None`. |
| `an_order_whose_key_cannot_be_made_is_order_refused_naming_the_key_error`: an order that passes today's checks on a day whose underlying name is 16 bytes (built as the file's other days are) answers `422 order_refused` with the code `key_out_of_range` (`http/replays/book.rs:25`, `ORDER_REFUSED`) | `tests/unit/app/replay/manual.rs` | Map the `KeyError` to `not_in_day`. |
| `test_a_view_at_ssp_schema_1_is_refused_naming_its_version` | `tests/python/ssp_worker/test_inputs.py` | Set `SSP_SCHEMA = 1`. |
| `test_a_market_table_at_ssp_schema_1_is_read` | `tests/python/ssp_worker/test_inputs.py` | Read the market table with `SSP_SCHEMA`. |
| `test_a_reentry_joins_its_event_by_leg_key_and_date`: a trade with the same leg and date but another key is not joined | `tests/python/ssp_worker/analyses/test_decisions_holding.py` | Drop the key condition at `adjusted.py:40`. |
| T1's sixteen goldens, unchanged | `tests/unit/core/backtest/golden*.rs` | They now read `key` columns. Run before the commit. |

Tests that assert ids change to keys. One example: `tests/unit/core/backtest/resolution.rs:182`, `sensex_s_atm_call_and_put_are_ids_253_and_254`, becomes the two `OPT:BFO:SENSEX:…` keys.

**The app's JSON tests this task breaks are T4's,** changed in this commit to read `key` text where they read `security_id` (T8 only checks they pass):
- **at runtime:** `tests/integration/app/results.rs:148`, `:179`, `:197`, `replays/attached.rs:164`, `replays/closed.rs:58` and `replays/not_applied.rs:63`; and `replays/book_candles.rs:49`, and the `fill_of` and `heard_event` helpers that would compare two missing values once the field goes: `replays/as_a_run.rs:25`, `stock_strategy.rs:106`, `hybrid_days.rs:21`, `candles_strategy.rs:22` and `:64`;
- **struct literals,** which stop compiling: `tests/unit/app/http/cancelled.rs:15`, `:26`, `:57`, `http/positions.rs:14`, `replay/book.rs:23`, `replay/book_view.rs:19`, `replay/book_charges.rs:79` and `replay/manual.rs:79`, and `tests/integration/app/replays/candles_strategy.rs:54` (`event.security_id`).

## Acceptance

- No `security_id` in `crates/ssp-core/src` outside `feed/` and `registry/`. None in `python/ssp_worker`. In `crates/ssp-app/src`, only the market routes T7 changes (`http/market_data.rs`, `http/market_series.rs`, and the `/api/v1/market/instruments/{security_id}` route at `http.rs:374`, which goes in T7), the IV route T7 names by key (`http/replays/iv.rs`) and the candle chain route T8 changes (`replay/candle_series.rs`).
- `RunInput`, `DaySetup`, `Rules` and `MinuteAsk` hold no registry, and `grep -rn "registry" crates/ssp-core/src/backtest crates/ssp-core/src/spec crates/ssp-core/src/sim` prints only `use` lines of `registry::market` and `registry::minutes`, and the SID-5 refusal's text at `backtest/candle_stock.rs:139` ("… have no registry key …"), which stays until T6c removes the refusal.
- Every run file is stamped 2 and read at 2 only. The market tables are stamped and read at 1 (`MARKET_SCHEMA`, set per table). The worker matches both.
- No run writes `instruments.json` and nothing reads it: `grep -rn "INSTRUMENTS_FILE\|InstrumentRecord\|fills_elsewhere\|charged_elsewhere:" crates tests` finds nothing. A BSE stock future is charged on BSE from its key, in a run and in every adjustment.
- T1's goldens pass. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, and `(cd python && uv run ruff check && uv run pytest ../tests/python)` pass. The UI's typecheck and Vitest pass untouched.

## Out of scope

- **Later tasks:**
  - the replay store (T5);
  - scan records, the catalogue, the run and replay gates, and the admin (T6);
  - the feed and the app's market-data routes (T7);
  - the IV route's name (T7);
  - the dashboard's types, URLs, names and the journeys, the candle chain route, and the book's `instrument` JSON (T8);
  - deleting the old runs and `registry/`, and the `--registry` flags (T9);
  - the docs (T11).
- **Stock options with `&` or `-`:** their candle chain days (KQ3, SID-10) need a reader that accepts such names (`archive/layout.rs:21-36` takes capital letters and digits). T6 builds it.

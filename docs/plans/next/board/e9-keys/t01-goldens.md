# E9 T1: golden outputs from today's engine, ids mapped to keys

**Task:** T1 of [E9](README.md). **Who:** the cloud agent. **Depends on:** nothing; it is the first commit of the round. **Changes:** tests and fixtures only. No file under `crates/*/src/`, `python/`, `ui/` or `migrations/` changes.

## Why

Every later task must leave each fill, trade, charge, slippage, event and P&L figure of the fixture runs as it is today (the README's acceptance 1). T1 records those figures now, with every `security_id` written as the instrument's key text, so T3 to T10 compare against one fixed record.

## What exists

- **Run benches,** each with the registry its run is given:
  - `tests/unit/core/backtest/support.rs`: `Bench::examples()`, `Bench::archive()` (the golden `registry.v1.sensex.log`), `Bench::holds(case)`, `Bench::sides()`. Each but `archive()` registers its archive into a temporary folder (`registered`, `Bench::fixture`), so its ids are the same at every run.
  - `tests/unit/core/backtest/matrix_support.rs`: the matrix `Bench` (the golden `registry.v1.matrix.log`), private to `tests/unit/core/backtest/matrix.rs`.
  - `tests/unit/core/backtest/ohlc_support.rs`: `OhlcBench` with `candle_ids()`, the candle fixtures registered once.
  - `tests/unit/core/backtest/ohlc_stock_support.rs`: `stock_bench()` (the `SIDS` candle root).
  - `tests/unit/core/backtest/hybrid.rs`: `HybridBench` (the `examples` archive and the `RUN` candles in one registry).
- **The files a run writes** (`crates/ssp-core/src/backtest/write.rs:53-77`): `fills.parquet`, `trades.parquet`, `daily.parquet`, `events.parquet` and the base view's `analysis/base/view/{daily,trades}.parquet`. A candle run adds `instruments.json` and `candle_fills.json` (`backtest/candle_run.rs:153-169`).
- **Where the id is stored:** `security_id UInt32` in fills (`results/fills.rs:185`), trades and the view's trades (`results/trades.rs:76`), and events, nullable (`results/events.rs:26`). `instruments.json` holds `{id, key}` with the old spelling (`backtest/record.rs:155-163`).
- **Old spelling to new:** the registry's `Key::spelling()` (`registry/key.rs:133-145`) writes a stock option `OPT:` and a stock future `FUT:`. SID-9 makes them `SOPT:` and `SFUT:`. Every other kind is spelled the same.
- **A model to follow:** `tests/integration/app/worker_files.rs:31-73` (`cell`) turns any Arrow cell into JSON, and `:19`, `:245` rewrite committed fixtures under an environment switch.

## What to build

1. **The harness,** `tests/unit/core/backtest/golden.rs`, wired as `#[path = "golden.rs"] pub(crate) mod golden;` at the top of `tests/unit/core/backtest/support.rs`. It holds:
   - `pub(crate) fn key_text(key: &Key) -> String`: `key.spelling()`, with the first field `OPT` replaced by `SOPT` when `key.kind() == SecurityKind::StockOption`, and `FUT` by `SFUT` when it is `SecurityKind::StockFuture`.
   - `pub(crate) fn of_folder(folder: &Path, ids: &Registry) -> Value`: reads a run folder's files as Arrow record batches with `parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder`, not through the row types, so the same code reads T4's files.
   - `pub(crate) fn of_rows(rows: Rows<'_>, ids: &Registry) -> Value`, with `pub(crate) struct Rows<'a> { fills: &'a [Fill], trades: &'a [Trade], events: &'a [Event], days: &'a [DailyRow] }`: builds each record batch from `T::fields()` and `T::columns(rows)`, as `worker_files.rs:75-90` does.
   - `pub(crate) fn check(name: &str, found: &Value)`: compares with `tests/fixtures/goldens/<name>.json`, or writes that file when `SSP_WRITE_GOLDENS` is set.
2. **A cell's JSON:** the cases of `worker_files.rs:31-73`: integers and floats as numbers, `Utf8` and dictionary text as strings, `Date32` as `YYYY-MM-DD`, `Decimal128` as a decimal string, a map as an object, null as null. A column named `security_id` is written as a column named `key`, its value `key_text(ids.key(id))`, or null for a null id. An id the registry lacks panics, naming the table, row and id: a golden run names every instrument.
3. **One golden is one JSON object.** Its members, each an array of row objects in the order the file or the rows hold them:
   - `fills`, `trades`, `days`;
   - `events`, without those whose `kind` is `lot_disagreement`;
   - `lot_disagreements`: those events, apart (KQ9);
   - `view_days` and `view_trades`: the base view's files (`of_folder` only);
   - `instruments`: the sorted, distinct key texts named by `fills` and `events`;
   - `candle_fills`: `candle_fills.json` without its `ssp_schema` member, or null when the run wrote none.

   `of_folder` also reads `instruments.json` when it exists, maps each record's `id` through `ids`, and panics unless that set equals `instruments`.
4. **Comparing.** `check` compares member by member and row by row:
   - **A difference** fails the test, naming the golden, the member, the row index, the column and both values. A different row count names both counts.
   - **`lot_disagreements`** never fail. Any difference is printed with `eprintln!` under the line `lot_disagreement differs in <name>:`, both lists in full, for the commit body (KQ9).
   - **A missing golden** fails with "no golden <name>; record it with SSP_WRITE_GOLDENS=1".
   - **Writing:** `serde_json::to_string_pretty` and a final newline.
5. **The defined order** (KQ1, KQ29): fills by `fill_id`, trades by `trade_id`, days by date, and events in the order the engine wrote them, which is how each file holds them today. No table of these runs is ordered by security id. `instruments` is the one member whose order changes by design, which is why it is stored sorted and compared as a set.
6. **The golden runs.** Sixteen, each one `#[test]` that runs its bench and calls `check`. The registry passed to `of_folder` or `of_rows` is the one the bench gave the run. `tests/fixtures/goldens/<name>.json`:

   | name | bench, document, range | test file (wired from) |
   |---|---|---|
   | `example_a` | `Bench::examples()`, `example()`, 2026-10-26 to 2026-10-28 | `golden_seconds.rs` (`determinism.rs`) |
   | `sensex_open` | `Bench::archive()`, `opening_second("SENSEX")`, 2026-10-29 | `golden_seconds.rs` |
   | `btst` | `Bench::holds("steady")`, `btst()`, `FIRST` to `NEXT` | `holds/golden.rs` (`holds.rs`) |
   | `positional` | `Bench::holds("steady")`, `positional(4, 1, "09:16:00")`, `FIRST` to `LAST` | `holds/golden.rs` |
   | `example_b` | `example_b::bench()`, `example_b()`, to `STOPPED` | `golden_matrix.rs` (`matrix.rs`) |
   | `future_held` | `Bench::new("regular")`, `hold::held(false, "09:15:04")`, to `NEXT` | `golden_matrix.rs` |
   | `stock_seconds` | `Bench::with_equity("regular")`, the future-and-equity document of `matrix_equity.rs:185-192`, to `FIRST` | `golden_matrix.rs` |
   | `ohlc_put_credit` | `OhlcBench::new()`, `put_credit()`, `MONDAY` to `FRIDAY`, `candles(&run_week(), PathOrder::Adverse)` | `golden_candles.rs` (`ohlc_holds.rs`) |
   | `ohlc_btst` | the BTST document of `ohlc_holds.rs:51-54`, `MONDAY` to `TUESDAY`, `run_week()` | `golden_candles.rs` |
   | `ohlc_positional` | `to_expiry()`, `MONDAY` to `TUESDAY`, `held_week()` | `golden_candles.rs` |
   | `ohlc_stock_future_equity` | `stock_bench()`, `"M&M"`, `[future(), equity()]`, `DAY` | `golden_candles.rs` |
   | `ohlc_stock_bse_future` | `stock_bench()` with the BSE charge row of `ohlc_stocks.rs:50-55`, `"INFY"`, `[future()]`, `DAY` | `golden_candles.rs` |
   | `ohlc_stock_options` | `stock_bench()`, `"INFY"`, `[option("pe","PE","sell"), option("ce","CE","buy")]`, `DAY` | `golden_candles.rs` |
   | `hybrid_carry` | `HybridBench::new()`, the BTST document of `hybrid.rs:291-297`, `hybrid_fields(FRIDAY, FIRST_SECOND_DAY)` | `golden_hybrid.rs` (`hybrid.rs`) |
   | `replay_candle` | `the_same(&read_only(&put_credit()), WEDNESDAY)`, with `of_rows` (no trades: `&[]`) and `candle_ids()` | `golden_candle_replay.rs` (`ohlc_replay.rs`) |
   | `replay_seconds` | `Replayed::of(&stopped_put_then_call())`: `outcome.fills`, `.trades`, `.events`, `[outcome.row]`, with `Bench::sides().registry` | `golden_seconds_replay.rs` (`book_replay.rs`) |

   - **Coverage:** these cover index options on NFO and BFO, index futures, a stock's future, equity and options, a BSE stock future, `&` in a name (`M&M`), BTST and positional holds on seconds and on candles, a hold carried from a candle day into a per-second day, and both replays.
   - **Wiring:** each test file is a child module, `#[path = "<file>"] mod golden_<x>;`, of the file named in brackets, so it can call that file's private helpers. All paths are under `tests/unit/core/backtest/`.
   - **Visibility:** in the matrix tests, make these `pub(super)`, a test-only change: `example_b.rs`'s `bench`, `example_b` and `STOPPED`, `matrix_hold.rs`'s `held`, and `matrix_equity.rs`'s `equity`.
7. **Record** with `SSP_WRITE_GOLDENS=1 cargo test --locked -p ssp-core golden`, then run it again without the switch. Commit the sixteen files. Put the base commit's hash (`git rev-parse HEAD` before the commit) in the body.

## Tests

| test | file | the failing control |
|---|---|---|
| the sixteen `*_equals_its_golden` tests (`example_a_equals_its_golden`, …, `a_per_side_day_replayed_equals_its_golden`) | the files in the table above | Change one `fill_price` in `tests/fixtures/goldens/example_a.json` by 1 and see `example_a_equals_its_golden` fail naming `fills`, the row and `fill_price`. Restore it. |
| the key spelling | the same | Make `key_text` keep `OPT` for a stock option and see `ohlc_stock_options` fail on `fills[0].key`. Restore it. |
| `a_missing_golden_is_refused_naming_the_switch` | `tests/unit/core/backtest/golden.rs` | `check("no_such_run", &json!({}))` must panic with that message (`#[should_panic(expected = "SSP_WRITE_GOLDENS")]`). Control: make `check` return when the file is absent, and see the test fail. |

## Acceptance

- `tests/fixtures/goldens/` holds the sixteen files, and `cargo test --locked -p ssp-core golden` passes without the switch.
- Recording twice gives the same bytes: `git status --short tests/fixtures/goldens` is empty after a second `SSP_WRITE_GOLDENS=1` run.
- No golden holds `"security_id"`, and no golden holds a path: `grep -l 'security_id\|/tmp' tests/fixtures/goldens/*.json` prints nothing.
- Every `key` value starts `IDX:`, `EQ:`, `FUT:`, `OPT:`, `SFUT:` or `SOPT:`. `ohlc_stock_options` names `SOPT:NFO:INFY:2026-11-24:150000:PE`, and `ohlc_stock_bse_future` names `SFUT:BFO:INFY:2026-11-26`.
- `git diff --stat HEAD~1 -- crates/*/src python ui migrations` is empty.
- The workspace's tests, clippy and fmt pass (rule 16).

## How later tasks use it

- **T2:** reads its fixture keys through `key_text` (T2's step 6).
- **T3 to T10:** run `cargo test --locked -p ssp-core golden` before each commit. Every golden passes unchanged. A task that changes `lot_disagreement` (T3) copies the printed differences into its commit body.
- **Never re-record:** no later task re-records a golden. A golden that fails is a bug, or a question for the report.
- **T4:** drops `ids` from `of_folder` and `of_rows` and the `security_id` branch, once every file carries `key`. No run writes `instruments.json` after T4 (README, `ssp_schema` 2), so T4 also drops `of_folder`'s `instruments.json` check. The `instruments` member stays, worked from `fills` and `events`, so the goldens' files do not change.

## Out of scope

- The registry, the engine and every stored format: T1 changes none of them.
- Golden checks on the VPS's real data: the local session compares the old and new images there.
- Store-backed runs: T5 compares a store v2 day against its archive day.

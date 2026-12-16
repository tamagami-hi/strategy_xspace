# T9: the fresh start (REL-5), and the registry's code deleted

**Task:** E9 T9. **Who:** the cloud. **Depends on:** T4 to T8. Nothing reads the registry once they have landed; this task deletes it.

REL-5: this release removes every result of a backtest or an analysis, and keeps everything else. **The trial ledger and the family trial counts are kept** (the operator, 2026-12-16, VAL-1), so later significance figures still count every variant tried before. Rule 9 does not apply to it, this time only. A rollback is the database backup the local session takes before the upgrade, not an image swap. The previous release cannot start on the migrated database: it queues a `registry_check` at start, and the constraint refuses it.

Lines cited are at `ec13969`. Where T6 already did a step (the job kind, `check scan` with `check register` deleted, the rebuild check and the withdrawn list retired, `peak.rs`, the admin page, the gates, the candle watcher, `check run`'s catalogue), check it and go on. T6's `still_register` (`registry/bridge.rs`) has kept the registry written for the readers T7 moved; it goes here with the registry, and only then can the no-candle-reads test (README acceptance 3, test 9) pass.

## What exists

**The tables** (`migrations/0001` to `0022`, plus T6's `source_days`):
- **backtest and analysis:** `runs` (`0001`; `sweep_id` cascades from `sweeps`), `run_adjustments` (FK to `runs`, cascade, and `trial_id` to `trial_ledger`), `shares` (FK to `runs`, cascade), `sweeps`, `holdouts` (`spent_run_id` FK to `runs`, no cascade), `analyses`. Walk-forwards are `sweeps` rows; a sweep's trials are `runs` rows with its `sweep_id`.
- **the trial ledger:** `trial_ledger` (`0001_init.sql:170-187`) and `family_trial_counts` (`:255-264`). No foreign key runs from either to `runs`, `sweeps` or `run_adjustments`: `trial_ledger.run_id`, `sweep_id` and `adjustment_id` are plain `uuid` columns, so deleting those rows is not blocked and leaves the ledger's ids naming rows that are gone, as a removed run does today. The one key the other way, `run_adjustments.trial_id`, goes with its rows.
  - Each trial's `daily_path` names its daily series, the view's `daily.parquet` inside its run's or sweep's folder. A run's removal first copies it to `users/<owner>/trials/<trial_id>.parquet` and repoints the row (`http/removal.rs:73-83` `kept_series`, `db/run_delete.rs:91-101` `move_trial`). `jobs/sweep_validation.rs:128-136` `read_series` reads a family's series through `read_table::<ViewDay>`, and leaves out, with a warning, one it cannot read.
- **mixed:** `jobs` (kinds in `jobs_kind_check`, last set by `0014_rate_import.sql:10-14`, and T6's migration) and `notifications` (`0010`: `subject_kind` `run` for `run_shared` and `share_stopped`, `strategy` for `strategy_copied`; `db/shares.rs:127`, `db/strategies/copies.rs:118`);
- **the rest:** `users`, `sessions`, `login_attempts`, `audit_events`, `strategies`, `strategy_versions`, `brokerage_plans`, `market_sessions`, `lot_sizes`, `charge_rates`, `risk_free_rates`, `exchange_holidays`, `market_events`, `market_event_spans`, `settings`, `lot_files`, `lot_days`, `special_sessions`, `freeze_quantities`, `full_weekend_sessions`, `tick_sizes`, `source_days`.
- **Usage and quotas** have no table of their own. `user_storage` (`0003`) sums `results_bytes` of runs, sweeps and analyses, and `db/usage.rs:18-32` counts their rows. They read 0 once the rows go. `users.storage_quota_bytes` is the admin's setting and stays.
- **Replays** have no table and no folder: a session lives in the app's memory (PRJ-13) and ends with it.

**The files:** results live under `<SSP_APP_DATA_DIR>/users/<owner_id>/`: `runs/<run_id>/` (a run's views and analyses inside it, `.<id>.partial` while written), `sweeps/<sweep_id>/`, `analyses/<analysis_id>/`, `trials/<trial_id>.parquet`, and `.deleted/` (`http/removal.rs:14-15`, `:59`; `jobs/builder.rs:60`; `jobs/sweep.rs:58-59`; the worker's `python/ssp_worker/jobs.py:89`, `:102`). Beside `users/`: `registry/`, `market/`, `lots/`, `tmp/`. The replay store lives under `SSP_CACHE_DIR`.

**The admin CLI:** `ssp-app admin reset-password` and `admin seed-stock-options` (`cli.rs:173-183`, `main.rs:58-61`). `admin/console.rs:91-96` `connect()` runs `connect_and_migrate` first. `admin/stock_seed.rs` is the model: one transaction, one audit row, `finish` prints a line.

**The registry's code** (outside `registry/`, `grep -rnw Registry crates` finds 140 lines in 51 files at `ec13969`; the id map counts 91 lines of the type's uses):
- `crates/ssp-core/src/registry/`: 20 files, 3,733 lines, and `pub mod registry;` in `ssp-core/src/lib.rs`. It also holds code with no id that others still import: `market.rs` and `minutes.rs` (the market table), `register.rs`'s `SourceDay`, `source_of` and `underlying_of`, `candles.rs`'s `list_candle_sources`, `candle_keys.rs`'s `left_out_by_registration`, `is_candle_source`, `candle_source` and `place_of`, and `key.rs`'s `Index::classified`.
- `ssp-core`: `registry/bridge.rs::still_register` (T6), called once by `jobs/market_scan.rs`.
- `ssp-app`: T6a deleted `check register` (`register.rs`, `register_report.rs`, `RegisterArgs`, `MissingRegistry`), `jobs/registry.rs`, the rebuild check (`db/jobs.rs:52-60`), `admin/withdrawn.rs` and its route (`http.rs:143-146`), and `Kind::RegistryCheck` with its queueing (`jobs/kind.rs:9`, `:22`, `:42`, `jobs/queue.rs:114`, `:119`, `lib.rs:238-242`, `:278-279`, `jobs/runner.rs:150-155`), and moved `peak_rss_kib` to `peak.rs`; T6b renamed `registry-check` (`http.rs:135-138`). Left for this task: `market_scan::registry_folder` and `Sources.registry` (`lib.rs:152`), `catalogue.rs:19-52`, `:102-109` (`Catalogues::registry`), `jobs/lot_days.rs:65-73` if it still reads the registry, and `check run`'s `--registry` (`cli.rs:22`, `cli_run.rs:13`, `:33`, `:127`, `:138-140`, `:170`; `check_run.rs:56`, `:100`; `check_run_report.rs:14`).
- `ui/src`: `pages/admin/RegistryState.tsx`, `WithdrawnDays.tsx`, `AdminMarketPage.tsx:11`, `:66-70`; `api/types/admin.ts:238-259`, `:289-297`; `pages/home/facts.ts:47-48`, `:98-102`; `DataAndMarket.tsx:12`, `:19`, `:41`, `:50`.
- **test helpers others import:** `tests/unit/core/registry/support.rs` (wired from `registry/mod.rs:39-41`) gives `archive_copy`, `copy_into`, `ARCHIVE_FILES`, `SENSEX_FILE`, `MATRIX_FILES`, `three_roots`, `fixture_archive`, `matrix_rows` and `registered` to `backtest/support.rs:14`, `catalogue/build.rs:5`, `catalogue/matrix.rs:5`, `clock/replay.rs:6`, `clock/sources.rs:8`, `sim/quote_matrix.rs:8`, `spec/strike_rules.rs:8`, `view/matrix.rs:8`, `view/series.rs:8` and `view/warmup.rs:7` (all under `tests/unit/core/`). `tests/unit/core/archive/support.rs` (268 lines, wired from `archive/mod.rs:15`) is their home.
- **comparisons that read the golden registries or `register_candles`:** T5 test 2, T6 tests 3, 4 and 9, and T1's `key_text` (with T2's fixture-keys test, its one caller left).
- tests: `tests/fixtures/registry/` (5 golden logs), `tests/unit/core/registry/` (26 files), `tests/integration/app/registry_shared.rs`, and the tests that open the registry folder through `market_scan::registry_folder` (T6 test 16). T6a deleted `tests/integration/app/{register,register_candles,register_market,register_matrix,register_withdrawn,admin_withdrawn}.rs` and `WithdrawnDays.test.tsx`, and moved `tests/unit/app/register.rs` to `peak.rs`.
- `python/ssp_worker/jobs.py:22`: `NEWEST_MIGRATION`, 23 since T6, pinned to the newest file by `tests/python/ssp_worker/test_jobs.py:143-145`.
- `release_manager/stacks/_shared/_ssp_data_home.sh:193` names `registry_check` in its advice ("registry_check makes the ids and market rows again from the archive").
- `tests/integration/app/seed.rs:46-50` asserts that a new database's audit rows are exactly `["admin_seeded"]`.

## What to build

### 1. The migration: `migrations/00NN_fresh_start.sql`

The next number after T6's `source_days` (`0024` if that is `0023`). It runs at start, before the runner and before the app serves (KQ23). In this order:
```sql
insert into audit_events (action, target_kind, detail)
select 'fresh_start', 'database', counted.counts
from (select jsonb_build_object(
    'runs', (select count(*) from runs), 'sweeps', (select count(*) from sweeps),
    'run_adjustments', …, 'shares', …, 'holdouts', …, 'analyses', …,
    'notifications', (select count(*) from notifications where subject_kind = 'run'),
    'jobs', (select count(*) from jobs where kind in (<the gone kinds>))) as counts) as counted
where exists (select 1 from jsonb_each(counted.counts) where (value)::bigint > 0);
delete from notifications where subject_kind = 'run';
delete from shares;
delete from run_adjustments;
delete from holdouts;
delete from runs;
delete from sweeps;
delete from analyses;
delete from jobs where kind in
    ('builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'registry_check');
alter table jobs drop constraint if exists jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in (
    'builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'transcode',
    'market_scan', 'lot_refresh', 'rate_import'));
```
- **Removed:** runs and their results, views and adjustments, analyses, sweeps and their trials' run rows, walk-forwards, hold-outs, their shares and notifications, and jobs of those kinds. Replays have no rows; the classification test (test 2) still guards against one appearing.
- **Kept:** users, strategies and their versions, admin tables, settings, audit rows, the market table, scan records, and `trial_ledger` and `family_trial_counts` (VAL-1). No foreign key blocks the deletes (What exists), so the ledger needs no change: its `run_id`, `sweep_id` and `adjustment_id` keep naming the gone rows, as after a removal.
- The gone job kinds include queued, claimed and running jobs. `market_read` goes because it serves an analysis (ANA-12). `registry_check` leaves the constraint here (T6 added `market_scan`); kept job kinds: `transcode`, `market_scan`, `lot_refresh`, `rate_import`.
- **The `fresh_start` audit row is written only when some count is above 0.** A new database, which every test and a first install migrate from empty, gets none, so `tests/integration/app/seed.rs:46-50`'s exact `["admin_seeded"]` still passes (test 1b).
- A strategy its owner removed stays removed (`removed_at`). Audit rows stay: an audit log is never cut here.
- Raise `python/ssp_worker/jobs.py:22` `NEWEST_MIGRATION` from T6's 23 to this migration's number (24), as `test_jobs.py:143-145` pins it.
- **The schema pins:** `tests/integration/app/seeds.rs:214-219` lists version 24. `schema.rs`'s `DATA_MODEL` (`:3-238`, with T6's `source_days`) changes for any table or column this migration changes; as written it changes only `jobs_kind_check`, so none.

### 2. The files: `ssp-app admin fresh-start`

An explicit command the local session runs once, after the upgrade and before the app serves again. Not a startup step.
- `cli.rs`: `Command::AdminFreshStart`, `admin fresh-start` in `USAGE`, `UsageError::FreshStartArgument` ("admin fresh-start takes no argument"), and the words of `MissingAdminAction` list it. `main.rs` calls `fresh_start::run_fresh_start()`.
- `admin/fresh_start.rs` (new): `pub async fn fresh_start(pool: &PgPool, data: &Path, now: OffsetDateTime) -> Result<FreshStart, FreshStartError>` and `pub fn run_fresh_start() -> u8`. It connects through `console::connect()`, so the migration has run.
- **It refuses while an app serves.** `ssp_app::run_with` (`lib.rs:89`), right after `connect_and_migrate`, takes `pg_advisory_lock_shared(hashtext('ssp_app_serving'))` on a connection it holds until it returns. A shared lock lets two apps serve one database, as `serve.sh` does. `fresh_start` takes `pg_try_advisory_lock(hashtext('ssp_app_serving'))` and holds it to its end. If that fails it returns `FreshStartError::Serving`: "ssp-app is serving this database: stop it first, since the fresh start removes folders a running app may write". An app that starts meanwhile waits at its lock.
- **First, it keeps every kept trial's series,** as a run's removal does (`kept_series`, `move_trial`): each `trial_ledger` row whose `daily_path` is not under `users/<owner>/trials/` is copied to `users/<owner>/trials/<trial_id>.parquet`, and the row's `daily_path` is set to it, in one transaction per owner. A file already gone leaves the row as it is, counted.
- **Then it removes,** under `<SSP_APP_DATA_DIR>/users/<owner_id>/`:
  - every `runs/<id>` or `runs/.<id>.partial` with no `runs` row of that id;
  - every `sweeps/<id>` with no `sweeps` row;
  - every `analyses/<id>` with no `analyses` row;
  - every `trials/<id>.parquet` with no `trial_ledger` row;
  - everything in `.deleted/`.

  A folder whose row exists is kept and counted, so results made after the upgrade are never touched. A name that is no UUID, or anything else under `users/`, is left and listed by path. Nothing outside `users/` is touched: `registry/` stays on disk, unread, and the replay store's `v1` folder stays (KQ18).
- **It is idempotent.** A second run copies and removes nothing and says so.
- **It prints one line of counts**: the series kept, those already gone, the folders removed per kind, those kept because a row names them, and the paths left. It writes one audit row, `fresh_start_files`, with the same counts. `SSP_APP_DATA_DIR` unset is `ConsoleError::NoDataDir`, refused.
- **It rewrites every kept trial series not at `ssp_schema` 2, wherever it lies** (the local session's choice, 2026-12-16): the series it copies, and the series already under `users/<owner>/trials/`, kept there by earlier removals (`http/removal.rs:73-83`).
  - The kept series are run files at `ssp_schema` 1, and their columns are unchanged by E9.
  - **In place, metadata only:** the same columns and rows, with the parquet metadata `ssp_schema` = 2, written to `.partial` and then renamed over the file. It reads the file with `parquet` directly, never through `read_table`, which refuses version 1 after T4.
  - So `read_series` (`jobs/sweep_validation.rs:128-136`), which accepts 2 only, reads every kept trial, and later significance figures both count and read the earlier trials.
  - A series already at 2 is left as it is, so the step stays idempotent. The line of counts says how many were rewritten.

### 3. The registry's code, deleted

1. **Move first what is still read.** Run `grep -rn "registry::" crates tests`. Give each item still imported a home, unless T6 gave it one:
   - **The test helpers first:** `archive_copy`, `copy_into` (with its private `inside_archive`), `ARCHIVE_FILES`, `SENSEX_FILE`, `MATRIX_FILES`, `three_roots`, `fixture_archive` and `matrix_rows` move from `tests/unit/core/registry/support.rs` to `tests/unit/core/archive/support.rs`. Repoint their importers (What exists): `backtest/support.rs:14`, `catalogue/{build,matrix}.rs`, `clock/{replay,sources}.rs`, `sim/quote_matrix.rs`, `spec/strike_rules.rs` and `view/{matrix,series,warmup}.rs`. `registered` cannot move, since it registers into a `RegistryWriter`: drop each call left, which T3 (the view), T4 (the run) and T6 (the catalogue, through `scanned`) have left with no use.
   - **Then freeze, as literal expected values,** every comparison that reads the golden registries or `register_candles`: T5 test 2 (`chain_slots_follow_the_axis_order`, `matrix_slots_follow_the_header_rows`), T6 test 3 (the day records and matrix keys, tokens and lots), T6 test 4 (`register_candles`'s `left_out`) and T6 test 9 (the registry's `holdings`). Run each once against the registry and write what it compared with into the test; a list too long for it goes in a text file beside `tests/fixtures/keys/fixture_keys.txt`, one value per line. Then compare with those. T1's `key_text` goes with T2's `the_fixture_keys_file_lists_every_key_of_the_golden_registries`, its one caller left; `fixture_keys.txt` is the frozen list.
   - `registry/market.rs` and `minutes.rs` go to `crates/ssp-core/src/market_table/` (`rows.rs`, `minutes.rs`). They are imported by about 20 files: the paths change, not the code.
   - **Their unit tests move with them, before `tests/unit/core/registry/` is deleted:** `tests/unit/core/registry/market.rs` and `minutes.rs` (wired at `registry/market.rs:267-269` and `registry/minutes.rs:283-285`) go to `tests/unit/core/market_table/` (`rows.rs`, `minutes.rs`), wired from the new files. Their days are seeded through the scan (T6's `scanned`, then `accepted_days`) or plain fixture day lists, not `registered` (`market.rs:256`, `minutes.rs:288`, `:303`). The same way, `candle_keys.rs`' listing-rule tests (`a_source_names_its_timeframe_segment_exchange_and_folder_and_reads_back_as_its_place`, `:31-76`, among them) move beside the listing code (`candles/listing.rs`).
   - `SourceDay`, `source_of` and `underlying_of` go to `crates/ssp-core/src/scan/`.
   - `list_candle_sources`, `candle_source`, `is_candle_source`, `place_of` and the left-out rules go to `crates/ssp-core/src/candles/listing.rs`. A name that says registration or registry is renamed to say key or scan.
   - `Index` (`Index::classified`) goes to `crates/ssp-core/src/instrument/index.rs`.
   - In `ssp-app`, check that T6a moved `peak_rss_kib` and `vm_hwm_kib` to `crates/ssp-app/src/peak.rs` and their tests to `tests/unit/app/peak.rs`.
   - Nothing else of `registry/` has a reader left: `bytes`, `log`, `record`, `table`, `writer`, `rebuild`, `withdrawn`, `summary`, `attributes`, `matrix`, `candle_instruments`, `security_kind`, `error`, the rest of `key` and `register`.
   - Only then delete (step 2).
2. **Delete** `crates/ssp-core/src/registry/` and `pub mod registry;`.
3. **`check run`'s `--registry` goes** (T5 took it from `check store`): `RUN_PATHS`, `RunArgs.registry`, its folder check and its report's `registry` (What exists), and `Given.registry` if a reader kept it past T6b (T6 step 12 removes it with its last reader). `check register` and `UsageError::MissingRegistry` went in T6a, with `check scan` in its place: check it, and define neither again.
4. **Delete `still_register`** (`registry/bridge.rs`, T6) and its call in `jobs/market_scan.rs`. With it gone the scan reads no candle file but one EQUITY header per new date, so the no-candle-reads test (test 9, moved from T6) passes now. **Delete** `market_scan::registry_folder`, `Sources.registry` and `Catalogues::registry`, and the registry-folder reads of the tests T6 test 16 lists (each test keeps what it checks without them). **Check that T6 removed** `register.rs`, `register_report.rs`, `jobs/registry.rs`, `admin/withdrawn.rs`, the `registry-check` and `withdrawn` routes, `Kind::RegistryCheck`, `db/jobs.rs:52-60` and the start and after-close `registry_check`.
5. **`jobs/lot_days.rs:65-73`:** if it still reads the registry, the underlyings kept are the catalogue's names, every index and stock it lists.
6. **The dashboard, if T6 left them:** `RegistryState.tsx`, `WithdrawnDays.tsx` and its test, the admin types at `admin.ts:238-259` and `:289-297`, the home's registry fact (`facts.ts:47-48`, `:98-102`, `DataAndMarket.tsx:41`, `:50`).
7. **The data-home script:** `release_manager/stacks/_shared/_ssp_data_home.sh:193` reads "market_scan makes the scan records and market rows again from the archive" in place of `registry_check`'s words.
8. **Tests and fixtures:** delete `tests/fixtures/registry/`, `tests/unit/core/registry/` (once step 1 has moved what it keeps), `registry_shared.rs`, and every `mod` or `#[path]` line naming them. The market-row tests (`market_days*.rs`, T6's `market_scan.rs`) keep their checks. Rewrite `tests/fixtures/later_days.py:3-4`: `archive/` never gains a file so that every test over it keeps its meaning (it named the golden registry). Generate nothing.

## Tests

1. `tests/integration/app/fresh_start.rs`, `the_fresh_start_removes_results_and_keeps_the_rest`:
   - Arrange: `TestDatabase::migrated()`, then `alter table jobs drop constraint jobs_kind_check`, `delete from _sqlx_migrations where version = <NN>`. Seed at least one row in every table: a job of each kind, `registry_check` included; a notification of each subject; a run with a view's adjustment, a share, a spent hold-out, a sweep with a trial, a trial-ledger row for the run and one for the adjustment, their family count, and an analysis. Count every table.
   - Act: `connect_and_migrate` runs the fresh start again.
   - Assert: every gone table holds 0 rows. Every kept table holds its count, `audit_events` one more, and `trial_ledger` and `family_trial_counts` hold their rows unchanged. `jobs` holds only the kept kinds and `notifications` only `strategy` subjects. The `fresh_start` row's counts equal the rows seeded. `user_storage` reads 0 and known for every user. An insert of a `registry_check` job is refused.
   - **Controls:** before the migration file exists, the re-run removes nothing and the assertion on `runs` fails. With `delete from trial_ledger;` added to the migration by hand, the assertion on `trial_ledger` fails.
   - **1b.** `fresh_start.rs`, `a_new_database_gets_no_fresh_start_row`: on `TestDatabase::migrated()` with nothing seeded, `audit_events` holds no `fresh_start` row, and `tests/integration/app/seed.rs:46-50`'s exact `["admin_seeded"]` passes unchanged. **Control:** drop the migration's `where exists …` by hand, and see both fail.
2. `fresh_start.rs`, `every_table_is_classified`: the public base tables (`information_schema.tables`, less `_sqlx_migrations`) equal the test's gone, mixed and kept lists exactly; `trial_ledger` and `family_trial_counts` are in the kept list. A future table, a replay table included, must be classified. **Control:** with `tick_sizes` taken from the kept list by hand, it fails.
3. `tests/integration/app/fresh_start_files.rs`, `the_fresh_start_keeps_each_trial_s_series_and_removes_every_result_folder_without_a_row`:
   - Arrange: a temporary data folder. For one owner: `runs/<r1>/analysis/base/view/daily.parquet` (no `runs` row; a `trial_ledger` row `t3` names it), `runs/.<r2>.partial/`, `runs/<r3>/` (a row exists), `sweeps/<s1>/`, `analyses/<a1>/`, `trials/<t1>.parquet` (no row), `trials/<t2>.parquet` (a row), `.deleted/<x>/` and `notes.txt`. Beside `users/`: `registry/registry.v1.log`, `market/daily/NIFTY.parquet`, `lots/dhan/2026-12-01.csv.zst` and `tmp/x`.
   - Assert: `trials/<t3>.parquet` holds r1's series byte for byte, and `t3`'s `daily_path` names it. r1, r2, s1, a1, t1 and `.deleted/`'s entry are gone. `r3`, `t2`, `notes.txt` (listed) and everything outside `users/` are kept. The counts are returned and the `fresh_start_files` audit row is written. A second run copies and removes nothing.
   - **Controls:** with the row check removed by hand, `r3` goes and the test fails. With the series copy skipped, `t3`'s series goes with r1 and the test fails.
4. `fresh_start_files.rs`, `the_fresh_start_refuses_while_an_app_serves`: hold `pg_advisory_lock_shared(hashtext('ssp_app_serving'))` on a test connection. The call returns `FreshStartError::Serving` and removes nothing. After the lock is released, it runs. **Control:** with the lock check removed by hand, the folders go.
5. `fresh_start_files.rs`, `a_serving_app_holds_the_serving_lock`: while a `TestApp` (`server.rs`) serves, `pg_try_advisory_lock(hashtext('ssp_app_serving'))` from another connection is false; after it stops, true. **Control:** without the lock in `run_with`, true while serving.
6. `fresh_start_files.rs`, `every_kept_series_reads_at_ssp_schema_2_wherever_it_lay`: one kept trial's series at `ssp_schema` 1 inside a run folder with no row (copied), and one already under `trials/` at 1, left by an earlier removal (not moved). After the fresh start both files' metadata say 2, their columns and rows are unchanged, and `read_series` returns both series' rows. A second run rewrites nothing. **Control:** rewrite only the copied series by hand, and see `read_series` leave the other out by name.
7. `tests/unit/app/cli.rs`: `admin fresh-start` parses, `admin fresh-start x` is `FreshStartArgument`, and `check run --registry r …` is refused as an unknown flag. `check scan`'s cases, and `check register`'s `UnknownCheck("register")`, stay T6's.
8. Python: `test_jobs.py:143-145` passes with `NEWEST_MIGRATION` at this migration's number.
9. **`tests/integration/app/no_candle_reads.rs`** (new; moved from T6, the README's acceptance 3). It copies the candle fixtures to a temporary root and makes every day file unreadable (mode 000), except the EQUITY files that `market_scan` reads. A test running as root, which mode 000 does not stop, also truncates them to zero bytes. It seeds the same `source_days` as a scan of the real fixtures, then asserts that these answer exactly as over the readable copy:
   - `market_scan`'s candle decisions;
   - `Catalogues::rebuild` and `GET /api/v1/market/underlyings`, after making the EQUITY files unreadable too.

   **Control:** put `still_register`'s call back in `market_scan` by hand, and see the scan fail on the unreadable files. A literal count of file opens needs inotify: a new crate, or `unsafe`, which the workspace denies.

## Acceptance

1. `crates/ssp-core/src/registry`, `tests/fixtures/registry` and `tests/unit/core/registry` do not exist.
2. `grep -rnw "Registry" crates` and `grep -rn "ssp_core::registry\|crate::registry\|registry\.v1\|RegistryCheck\|registry_unread\|awaiting_registration\|still_register\|registry_folder\|withdrawn\.v1\.json\|WITHDRAWN_FILE\|registry_withdrawn\|admin/withdrawn\|market/withdrawn\|WithdrawnDays" crates tests ui/src ui/tests` find nothing. The withdrawn machinery is matched by these exact names, never by the word `withdrawn`, which `order_withdrawn` (`sim/awaiting.rs`) and others use. The exceptions:
   - migrations `0001` to `0014`, T6's and this task's, which name `registry_check`;
   - `fresh_start.rs`, which seeds one, and `fresh_start_files.rs`, which makes a `registry/registry.v1.log` to see it kept;
   - `release_manager/` and `tests/release/`, whose `SSP_REGISTRY_ROOT` mount stays this release.
3. `grep -rni "registry" ui/src` finds nothing.
4. README acceptance 2, 3 and 7 hold: no test reads `registry.v1.log`; the scan opens no candle file but one 1MIN EQUITY header per new date (test 9); and the fresh start removes exactly REL-5's list, keeping the trial ledger and the family trial counts with every series they name, each readable at `ssp_schema` 2.
5. A new database's audit rows are `["admin_seeded"]` alone (test 1b).
6. `cargo fmt --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked`, `ruff` and `pytest`, `npm run typecheck` and `npm test` pass.

## Out of scope

- Running the migration and `admin fresh-start` on the test stack and live, and the backup before them: the local session.
- Removing the `registry/` folder, the replay store's `v1` folder and the `SSP_REGISTRY_ROOT` mounts in `release_manager/`: the local session, once the release is accepted.
- `check scan` and the candle watcher (T6).
- `release_manager/stacks/_shared/_ssp_rollback.sh` (its `ssp_update_registry` call, `:127`): left alone. The local session handles a rollback, by the database backup.
- Marking SID-1 to SID-7 replaced (`docs/records/`): the local session. The docs: T11. Memory: T10.

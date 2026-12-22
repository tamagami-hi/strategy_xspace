# E27, part 3: `check run`, the results routes, the market scan and the feed

Read [the README](README.md) first: its ownership model, its proof rules and its order of work bind every task here. Line numbers are at `1239c9b`. None of these tasks changes the backtest engine but T4's small calendar function.

## T4: `check run` scans only what its run reads

**Read again today.**
- `check_run_source.rs:110-130` (`scanned_for`) calls `scan_where`, which fully decodes every source of the traded underlying in range: for an index strategy its chain **and every INDICES_FnO matrix day**, for a stock strategy every STOCKS day. `walked` (`:132-153`) then decodes each day again, twice for a matrix (T5). So a stock `check run` decodes each STOCKS day three times, about 7.5 s of decompression a day at 2.5 s a decode (the archive survey of 2026-10-28, one core). An index-option strategy scans INDICES_FnO days its run never reads (it has no matrix: `backtest/matrix.rs:190` `source_kind`, `needs_matrix` at `:198-212`).
- `check_run_source.rs:93-97` calls `index_days(&args.archive)` (`calendar/days.rs:80-83`), which reads the header of every chain day of every underlying in the whole archive; `build_catalogue` uses only the days inside the query (`catalogue/build.rs:47-55`), but still makes an empty entry for an underlying with no day in range (`:54`), so every underlying's folder must still be listed.
- The server's builder job does neither: the catalogue is in memory and the scan rows come from the database.

**Change** (the CLI and one calendar function).
- (a) In `scanned_for`, keep matrix sources only when `source_kind(&given.document)` is `Some` (it is `pub`).
- (b) `calendar::days::index_days_within(root, from, to)`: list every underlying folder, read headers only for days in range, and for an underlying with no day in range keep its first listed day (one header), so `build_catalogue` still makes its empty entry (`build.rs:54`). `IndexDay::read` is the only constructor, and an out-of-range day is never read past `query.holds`. Used at `check_run_source.rs:94`.
- (c) Not built unless the operator's study loops rerun `check run` over one range: an opt-in `--scan-cache <dir>` under `.temp/` keyed by each segment's relative path, size and `mtime_ns`. Today's `ScanRecord` (`scan/mod.rs:69-81`) holds no per-file stat, so the key would be stored beside it.
- The report gains `scanned: { chain_days, matrix_days }`, printed by `check_run_report.rs` (its reader).

**Ownership.** Nothing is held: scan records are small owned structs that replace decoded days.

**Tests first.**
- `tests/integration/app/check_run.rs`, `an_index_option_run_scans_no_matrix_day`: `scanned.matrix_days` 0. It fails only to compile first; prove it by putting the matrix sources back by hand.
- `tests/unit/core/calendar/days.rs`, `index_days_within_reads_only_the_range_and_names_every_underlying`.
- `tests/unit/core/catalogue/build.rs` (or a new `within.rs`): over fixtures where one underlying has no day in range, the catalogue from `index_days` equals the catalogue from `index_days_within` for the same `Query`. Passes at once; prove it by leaving out the kept day of that underlying by hand (its empty entry then goes). Dropping `build.rs:54` proves nothing: both catalogues then lose the entry and still match.
- Guards: `check_run.rs`, `check_run_ohlc.rs`, `check_store.rs`.

**Same bytes:** the run's files under `<out>/run/` are unchanged; only the report gains a field. **Memory:** lower. **Blast radius:** low (CLI, `calendar/days.rs`). **Journeys:** none. **Who:** cloud; local re-measures R1 and R3 (`check run` is how M0 measures, so its own time drops: report the run's `timing.run_ms` beside `wall_ms`).

## T15: analysis outputs checked against the row's summary

**Read again today.** `own_report` (`http/analyses.rs:100-104`) reads `manifest.json` and `report.json`, the largest JSON on an analysis page, for `/report`, every `/figures/{name}` and every `/tables/{name}` (`outputs()`, `:118-123`), and in `read` (`:135-166`): (2 + figures + tables) × 2 JSON reads a page. The row's `summary` already holds `figures` and `tables`: the supervisor's `checked` returns them (`python/ssp_worker/report.py:133-147`) and `jobs.py:177` stores them.

**Change.** `figure` and `table` check names against `row.summary["figures"]` and `row.summary["tables"]`, and `read` lists them from there (the same lists: `checked` returns report.json's own, `report.py:101-105`); all keep the small `manifest.json` `analysis_id` check, and read `report.json` only for `/report`, or when the summary lacks the key (rows written before it, rule 9).

**Tests first.** `tests/integration/app/analyses.rs`: `a_listed_figure_is_served_when_report_json_is_unreadable` (corrupt `report.json`, ask for a figure the summary lists: today 404 or 409 from `no_outputs`, after the fix 200), and `a_figure_the_summary_does_not_list_is_not_found`. Guards: `analyses.rs`, `analyses_list.rs`, `analyses_compare.rs`, `analyses_sweep.rs`.

**Same bytes:** the figures and tables served are the files on disk, as today. **Memory:** lower. **Blast radius:** low (`http/analyses.rs`). **Journeys:** `charts.spec.ts`, `readsOnce.spec.ts`. **Who:** cloud.

## T16: a run's files read once per request

**Read again today.** The Overview tab sends five requests (`ui/src/results/RunView.tsx:148-149`, `OverviewTab.tsx:43,84,85`). Per Overview load the server reads `fills` 5 times, `run.json` 3, the view's `daily` 3, the view's `trades` 2 and `events` 2 to 3 (the routes: `http/results.rs:142-154` `/metrics` with `unknowns_of`, `http/unknowns.rs:87-112`; `/daily` `:156-210`; `http/equity.rs:43-55`; `http/breakdown.rs:160-166`; `/fills` `:301-320`). Only three repeats are inside one request:
- `/trades` (`http/results.rs:238-252`) reads `run.json` twice, the second time with a full parse of the strategy document (`positions_of` → `stored_books` → `document_of`, `http/positions.rs:31`, `metrics/stored.rs:33-42`);
- `/compare` reads each run's view `daily` twice (`http/compare.rs:129-134`);
- `/metrics`' legacy recount for runs stored by legs (`http/positions.rs:14-28` → `metrics/stored.rs:44-68`) reads `run.json`, `fills`, `trades`, `path`, the view's `daily` and `trades` and `view.json` again.

Every other repeat is across separate requests. Each read costs milliseconds (the audit's estimate); M0 times them (`curl -w '%{time_total}'` on the test stack's largest run).

**Change.** New `http/run_files.rs`:

```rust
pub(crate) struct RunFiles<'o> {
    opened: &'o Opened,
    record: OnceLock<Result<Option<RunRecord>, String>>,
    books: OnceLock<Result<Books, String>>,
    fills: OnceLock<Result<Vec<Fill>, String>>,
    view_days: OnceLock<Result<Vec<ViewDay>, String>>,
    view_trades: OnceLock<Result<Vec<ViewTrade>, String>>,
    events: OnceLock<Result<Option<Vec<Event>>, String>>,
}
impl RunFiles<'_> {
    pub(crate) fn fills(&self) -> Result<&[Fill], ApiError> { /* get_or_init, the Err mapped to ApiError::internal */ }
}
```

- It follows `candles/delta.rs:77`'s `OnceCell<Result<…>>` pattern, caching the `Result` because `get_or_try_init` is unstable.
- **`OnceLock`, not `OnceCell`.** `unknowns_of` awaits a query (`http/unknowns.rs:96`) while it would hold `&RunFiles`; `&OnceCell` is not `Send`, so the handler's future would stop being `Send` and axum's `Handler` bound would fail to compile. The other way also works: every `.await` first, then all the file work in one synchronous function.
- Handlers make `RunFiles::new(&opened)` and pass `&files` to `unknowns_of`, `Sessions::of(files.record()?)`, `positions_of(files.books()?)` (`Books` built from the record already read), `Cancelled::of` and `RowParts::new`. Handlers that change rows (`Sessions::on_days`, `on_trades`, `Cancelled::on_fills`, `Cancelled::on_trades`) take an owned copy (`.to_vec()`): a memory copy, not a read.
- The struct lives for one request and is dropped at its end: nothing crosses requests (README model, rule 8).

**Tests first.** `tests/unit/app/http/run_files.rs`, `a_file_is_read_once_per_request`: read `fills`, delete the file, read again, the same rows. Prove it by removing the `OnceLock` once. Guards on every response's bytes: `tests/integration/app/results.rs`, `results_arrow.rs`, `runs_reads.rs`, `run_unknowns.rs`, `positions.rs`, `run_slippage.rs`, `analyses_compare.rs`.

**Same bytes:** every route's body is unchanged (the guards). **Memory:** the same peak: `unknowns_of` already holds days, trades, fills and events together. **Blast radius:** medium (`http/results.rs`, `http/unknowns.rs`, `http/positions.rs`, `http/compare.rs`, new `http/run_files.rs`). **Journeys:** `readsOnce.spec.ts`, `steady.spec.ts`, `charts.spec.ts`. **Who:** cloud; local times the routes on the test stack.

A separate small fix, not in this task: these parquet reads run on tokio worker threads inside `async fn`s (for example `http/results.rs:174`); a handler's reads in one `spawn_blocking` would free the runtime. List it in the report if seen.

## T17: the market scan by date, one NIFTY marks day, merges per chunk

**Read again today.** `jobs/market.rs:199-204` calls `write_market_days` with one day at a time (`std::slice::from_ref(day)`), so the grouping by underlying inside `market_table/rows.rs:196-235` never batches. Each call decodes its day with QUOTES (`rows.rs:209`); for any underlying but NIFTY decodes NIFTY again with no columns, for VIX (`:211-213`); then reads and rewrites the whole `market/daily/<U>.parquet` (`merge_into`, `:247-265`) and `market/minutes/<U>.parquet` (`minutes.rs:249-265`). After one close with six indices, NIFTY is decoded six times. A first scan, a fresh start or a rate import's `write_again` from a date (`jobs/rate_import.rs:146-157`) rewrites files that grow each time: O(N²) in the dates. Also, `jobs/market_scan.rs:112-122` decodes each new source-day for its `ScanRecord`, and the market row decodes it again: two decodes a new chain day a close (left as it is here; noted for T24's listing).

**Change.**
- Core, new `market_table/batch.rs` (`rows.rs` is at 269 lines): `pub fn write_market_dates(archive, data, days, sessions, rates, stop, chunk_dates) -> MarketBatch`.
- Group `days` by date. For each date, if any underlying other than NIFTY is due, open **one** zero-column NIFTY `DayColumns` (frames with spot and VIX only, about 0.5 MB, estimate) and lend `&nifty_marks` as the `vix: Option<&DayColumns>` that `market_row` already takes (`rows.rs:219`). NIFTY's own row keeps using its own QUOTES day (`:214-215`). Each underlying's QUOTES day is opened, borrowed by `market_row` and `minute_rows`, and dropped before the next opens.
- Owned rows accumulate per underlying; merge once per underlying per chunk of dates (for example 30), at the end, and on stop. A failing day goes to `refused` instead of aborting the batch, keeping today's isolation per day.
- App: `jobs/market.rs:191-220` hands every day and `stop` to the new function. The JSON summary keeps its keys and adds `merges`; its reader is the scan's closing log line (`jobs/market_scan.rs:146-156`), because no page shows a market scan's summary today.
- **Do not** keep NIFTY's QUOTES day alive while other underlyings open theirs: that would put two QUOTES days in memory where today there is one plus a small marks day.

**Ownership.** The marks day is owned by the date's loop turn and lent to every underlying of that date; each QUOTES day is owned by its own inner turn. Rows are owned and moved into the merge.

**Tests first.**
- A new `tests/unit/core/market_table/batch.rs` (the test file `rows.rs` is at 313 lines): `a_batch_writes_the_files_one_day_at_a_time_writes`, on NIFTY, BANKNIFTY and SENSEX fixture days, comparing the parquet rows and the files' bytes both ways. A characterization test that passes at once; prove it by passing `None` as BANKNIFTY's VIX by hand (its `vix_open` and `vix_close` then differ). Lending NIFTY's QUOTES day instead proves nothing: `market_row` reads VIX from the frames (`vix.vix(..)`), which a zero-column day holds too. Then `a_refused_day_leaves_the_others_written` and `a_stop_keeps_the_dates_already_read`.
- `tests/unit/app/jobs/market.rs`: `each_underlying_is_merged_once_per_chunk`, asserting `merges`. It fails to compile first; prove it by setting the chunk to one date.
- Unchanged: `tests/integration/app/market_scan.rs`, `scan_memory.rs`.

**Same bytes:** `merge_into` keys by date in a `BTreeMap` and `merge_minutes` sorts by `(date, minute)`, so one merge a chunk writes the rows N merges of one day write. **Memory:** about the same peak (one QUOTES day plus a 0.5 MB marks day); rows held a chunk about 30 × 6 × 376 ≈ 68k rows, about 7 MB (estimate). **Time:** NIFTY decodes a date drop from 1 + (U − 1) to at most 2; on a rewrite of N dates, merges drop from N·U to U·⌈N/30⌉. **Blast radius:** medium (the market table writer and its job). **Journeys:** `admin.spec.ts`, `homeCalendar.spec.ts`. **Who:** cloud; local times a scan's job on the test stack.

## T18: feed candles grouped by origin

**Read again today.** `feed/candles.rs:139-178` loops over instruments; for each it calls `self.days(origin, from, to)` (`:145`), which lists the folder, reads every header in range and opens the store `Catalog` per day (`feed/days.rs:18-52`, `:65-72`), then `self.read(&[asked], range)` per day for **one** instrument (`:158`). `read` already groups instruments by origin and walks each origin once (`feed/series.rs:186-221`, groups at `:286-296`); the candle route never gives it more than one. Up to 20 instruments a request (`ssp-feed/src/routes_candles.rs:17`). The audit's estimate: 20 instruments × 31 days ≈ 13 min against about 45 s grouped.

**Change.** Build every `Asked` up front; call `days()` once per distinct origin (`BTreeMap<origin name, Vec<DayRow>>`); for each date make one `read` over every instrument that has a day there, split the rows back by `row.instrument`, and build bars per instrument with its own `close_of`. Keep the final sort `(bar.start, instrument)` (`:180-182`) so the JSON is byte-identical. Check `is_over` per date.

**Tests first.** `tests/unit/core/feed/candles.rs`, `twenty_instruments_of_one_origin_equal_one_at_a_time`. Passes at once; prove it by breaking the row split. `tests/unit/feed/routes_candles.rs` passes unchanged.

**Memory:** one date's rows for every instrument at once, about 20 × 22,500 × 60 B ≈ 27 MB at the cap (estimate), inside `ssp-feed`'s 256 MiB; the feed's memory test measures it. If it is too much, feed the samples straight into per-instrument bar builders through `walk_group`'s sink. **Blast radius:** feed only. **Journeys:** none. **Who:** cloud; local runs `ssp-feed check` on `beonedge`.

## T19: a feed stream keeps its scan and cursors across pages

**Read again today.** `ssp-feed/src/stream.rs:242-247` runs the whole stream in **one** `spawn_blocking` closure; `write_keys` (`:37-73`) loops pages inside it, calling `feed.read_page` each page (`:53`). Each page runs `read_chain` (`feed/read_archive.rs:52-121`), which lists the files again (`:64-66`), runs a full `scan_day_axes` (`:67`) and builds new `Cursor`s (`:76-81`) that decode from the file's start up to `resume_ms` (`archive/cursor.rs:34-37`, `:68-71`); a matrix origin's `read_matrix` (`:210-264`) does the same. So a stream of P pages decodes the day about P times for the scans plus about P/2 for the cursors. `check_range` runs `days()` once per key, not per origin (`stream.rs:221-225`). Only a `Last-Event-ID` reconnect is a new request.

**Change.** `Feed::walk_pages(&self, asked, range, page_bytes, sink: &mut dyn FnMut(Read) -> ControlFlow<()>)` in core. For each origin it owns `files` and the axes scan as locals for the life of the stream, and its `Cursor`s borrow those locals across pages: a plain borrow in one function frame, with no self-referential struct and no `Arc`. It cuts pages exactly as `read_page` and `write_keys` do today (`Page::cut`, then `whole_seconds`), so the frames sent are identical; `whole_seconds` (`ssp-feed/src/stream.rs:27-35`) moves into core beside `Page`, because the next page's resume point comes from it and `ssp-core` cannot call `ssp-feed`. `write_keys` passes a closure that writes frames. Deduplicate origins before `check_range`. Store-backed days (`read_store`) already seek by block; keep them.

**Tests first.** New `tests/unit/core/feed/pages.rs`: `walked_pages_equal_the_paged_reads` (passes at once; prove it by skipping a page boundary) and `pages_open_each_segment_once`: over a stream of at least three pages, T1's counter gives each segment `opened` 2 (its axes scan and one cursor), where today it gives 2 a page; prove it by recreating the cursors each page. It counts with T1's hook in `source::open`, so T19 needs T1. A `reopen` closure as in `MatrixPlan::build_reading` (`archive/matrix/plan.rs:39-59`) cannot see these opens: a `Cursor` reopens through `source::open` itself (`archive/cursor.rs:68-71`). `tests/unit/feed/stream.rs` passes unchanged.

**Memory:** the same a page, plus one day's scan entries, which every page builds today anyway. **Blast radius:** feed only (`feed/{series,read_archive,page}.rs`, `ssp-feed/src/stream.rs`). **Journeys:** none. **Who:** cloud; local runs `ssp-feed check` and the feed's memory test.

## Only if measured

### T27: run files kept across requests, under a byte cap

Only if T16's timings on the test stack show the routes' reads matter. A bounded process cache in `AppState`: entries `Arc<[Fill]>`, `Arc<[ViewDay]>` and the like, keyed by `(path, len, mtime_ns)`, least recently used by bytes (for example 32 MiB), the cap taken out of another line in `config/resources.rs` so the job sums still hold (rule 8: never raise the app's cap unasked; the operator's word on the line). Keying per file is safe: run folders are written once and renamed; `keep_positions`, `keep_session_dte` and `keep_metrics` only add files (`http/positions.rs:83-97`, `http/run_days.rs:73-90`); `restamp` rewrites by rename (`results/restamp.rs:27-51`), which changes the mtime. The `Arc` is the entry's owner; a request clones it and drops the clone at its end.

## Smaller reads (verified; not tasks unless a measurement asks)

| Read again | Where | Fix |
| --- | --- | --- |
| Attribution reads `run.json` twice | `exposure/stored.rs:52-53`, then `exposure/held_on/run.rs:27-28` | pass the record in |
| Margin reads the run's `trades.parquet` and drops it | `margin/stored.rs:12-17` → `exposure/stored.rs:59` | split `StoredView::read` |
| Sweep validation reads the family's daily files once per window | `jobs/sweep_validation.rs:95-160` | read each path once into a map before the loop |
| `check run` reads back what it wrote with no adjustment | `check_run.rs:162`, `check_run_files.rs:33-46` | move `Files::read` inside the adjustment branch |
| The catalogue rebuild after each scan re-reads every chain header and walks every stock's candle folders | `catalogue.rs:64-90` | carry the last build's headers; re-read new or changed days |
| The view copied into each market read's folder | `exposure/step.rs:71-73` | `fs::hard_link`, with a copy as the fallback (both paths under the app data folder; files only replaced by rename) |
| The Python child reads `job.json` twice; the sweep worker reads the CSCV and CPCV tables twice | `child.py:259` then `:203`; `sweep_inputs.py:105` then `:111` | read the bytes once (Python, outside this milestone's Rust scope) |

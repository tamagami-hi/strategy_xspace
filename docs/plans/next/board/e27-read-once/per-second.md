# E27, part 1: the counter, the per-second engine and the archive

Read [the README](README.md) first: its ownership model, its proof rules and its order of work bind every task here. Line numbers are at `1239c9b`.

## T1: an open counter for tests (no behaviour change)

**Why.** No test can see how often a run opens a file. No counter exists in `archive/`, `store/`, `candles/` or `clock/`. The test-side `Counted` (`tests/unit/core/backtest/warm.rs:31-57`) sees only opens through its own `Opens`, not the ones a run makes inside.

**Where every open passes.** `archive::source::open` (`archive/source.rs:14-21`) opens every archive and candle file: chain headers (`archive/chain/scan.rs:75`), segment scans (`archive/segment.rs:197`), plan builds (`archive/chain/plan.rs:34`, `archive/matrix/plan.rs:36`), cursors (`archive/cursor.rs:70`) and candle files (`candles/read.rs:141`).

**Change.**
- New `tests/unit/core/archive/opens.rs`, included from `archive/source.rs` beside its existing tests module: `#[cfg(test)] #[path = "../../../../tests/unit/core/archive/opens.rs"] pub(crate) mod opens;`. It holds:
  - `static OPENS: Mutex<BTreeMap<PathBuf, Count>>`, where `Count { opened: u32, headers: u32 }`;
  - `pub(crate) fn note(path: &Path)` and `pub(crate) fn note_header(path: &Path)`;
  - `pub(crate) fn take(root: &Path) -> BTreeMap<PathBuf, Count>`, which removes and returns the entries under `root`, as relative paths, with `Count::decodes()` = opened − headers.
- Hook lines, each `#[cfg(test)]`: `opens::note(path)` at the top of `source::open`; `opens::note_header` in `scan_header` (`archive/chain/scan.rs:69`) and in the candle header readers (`candles/read.rs`, `candle_header` at `:126` and `chain_header` at `:131`).
- **Global and keyed by path,** because the clock opens on spawned threads (`clock/opening.rs:25`), so a thread-local misses them. Unit tests run in parallel in one process, so every counting test copies its fixtures into its own `TempDir`. One helper, `copied(root) -> TempDir`, in `tests/unit/core/candles/support.rs`; it replaces the two hand copies that exist (`tests/unit/core/backtest/ohlc_daily.rs:150`, `ohlc_bars.rs:249`, rule 17).
- A `cfg(test)` statement inside a `src` function is new to the crate: record it under the build log's "Decided".
- **Not counted:** Dhan CSVs (`File::open` in `costs/ticks.rs`) and the replay store's files. `strace` covers them on `falcon` (README, R8). `ssp-app`'s integration tests cannot see `ssp-core`'s `cfg(test)`; they count through report fields instead (T4).

**Tests first.** `tests/unit/core/archive/opens.rs`, `counts_every_open_and_header_under_its_root`: on a copied candle day, two `read_chain` and one `chain_header` give `opened` 3, `headers` 1 and `decodes()` 2 (a header read is an open too), and `take` empties the root. New code: prove it by removing the hook line once.

**Same bytes:** no line runs outside tests. **Memory:** none outside tests. **Blast radius:** four hook lines in `src`, one test module, one helper. **Journeys:** none. **Who:** cloud.

## T2: VIX read from the run's own day, at its three sites

**Read again today.** `days.rs:115-122` passes `own_chain = trades_options(document)` to `VixSource::new`. `vix.rs:50` returns `Own` only when the VIX origin is the traded name and that flag holds; otherwise it builds a second `Clock` over NIFTY with no columns (`vix.rs:53-68`). The run's own sources hold NIFTY's chain whenever `index && reads_chain` (`matrix.rs:244`). So a NIFTY document with no option legs that still needs the chain decodes NIFTY twice a day, archive-backed: a spot breakout, a chain expression, futures legs with a spot read. The same rule is at `hybrid.rs:92-99` and in `named_sources` (`backtest/expressions.rs:292-304`). Cost: about one decompress a day, about 0.3 s of CPU (estimate from the 0.43 s day open). How often such documents run is unknown: the local session checks `.temp/strategies/`.

**Change.** `pub(super) fn vix_from_own_day(document: &Document) -> bool { needs_chain(document) }` in `vix.rs`, used for `own_chain` at the three sites.
- **Not the audit's flag.** With `index && reads_chain`, an optional chain (`chain_optional`, `run_source.rs:73`) is dropped on unreadable or untrusted days (`run_source.rs:37-41`), so `VixDay::Sources` would find no chain (`vix.rs:117-120`) and VIX would turn unknown where the separate clock reads it today. With `needs_chain`, `chain_optional` is false, so every opened day carries its chain or the open fails and the day is left out.
- A stock's name is never `NIFTY`, so stocks are unaffected.

**Ownership.** `Own` hands each runner `VixDay::Sources(Arc::clone(day))` of the day already open (`vix.rs:84-86`). No new type, no lifetime.

**Tests first.**
- `tests/unit/core/backtest/vix.rs`, `a_nifty_strategy_that_needs_its_chain_without_options_decodes_the_nifty_day_once`: copy `tests/fixtures/examples/matrix-runs/regular` (two NIFTY chain days, two `INDICES_FnO` and two `STOCKS` days) with `copied`; the document trades a current-month future on NIFTY, enters on `spot > 0 and time >= 09:20:00`, and has a VIX filter. Assert `decodes()` is 1 for each `INDICES/NIFTY/*.bin.zst`. Fails today with 2.
- Same file, guard `its_daily_vix_is_the_vix_of_the_nifty_day_opened_alone`: `vix_open` and `vix_close` equal those of `DaySource { columns: vec![] }.open(date)`. Passes before and after.
- `tests/unit/core/backtest/named_reads.rs`, guard `an_optional_chain_keeps_its_vix_on_a_day_whose_axis_is_untrusted`. Passes today; prove it by putting the audit's flag in once (it then fails).
- `tests/unit/core/backtest/hybrid.rs`, `a_hybrid_runs_per_second_days_decode_the_nifty_day_once`: the same count on a hybrid run's per-second days. Fails today with 2.

**Same bytes:** `filters.rs`, `golden_seconds.rs`, `ohlc_vix.rs`, the README's goldens. `days_opened_cold` in `check run`'s report drops by the VIX clock's cold opens (`walk.rs:280-286`); it is not a stored field. **Memory:** lower by one VIX-only NIFTY day (frames, axes, strikes, no cells; 1 to 3 MB, estimate) and one prefetch thread. **Blast radius:** three call sites. **Journeys:** `journey.spec.ts`. **Who:** cloud; local re-measures R1, R2 and R8.

## T5: a matrix day in one pass, and the chain's store fallback too

**Read again today.** `plan_matrix_day` (`archive/matrix/plan.rs:75`) streams every segment once (`scan_matrix_day`, `:80`). `MatrixPlan::build` (`:35-37`) reopens each segment and streams it again (`fill`, scan at `:172`), refusing the day if it "changed between its two reads" (`:195-199`). Callers: the archive path in `clock/sources.rs:211-225`, the store's matrix plan (`store/day_source.rs:113-158`, twice) and `MatrixDay::open` (`archive/matrix/day.rs:43-50`, called only from tests). Warm-ups and windows go through the same `Sources::open`. Every run asks for one symbol (`backtest/matrix.rs:238-241`). Cost: STOCKS about 2.5 s more a day (a 5.83 GB raw day takes 2.5 s to decompress on one core, the archive survey of 2026-10-28), INDICES_FnO about 0.06 to 0.1 s (estimate). The same two passes sit in the chain's store fallback: `store/day_source.rs:99` calls `plan_day(..).build()` where `open_day` with the budget does one pass (rule 17).

**Why a borrow cannot fix it.** The first pass keeps nothing to lend. The fix is one pass, as the chain already does (`archive/chain/once.rs:41-65`).

**Change.**
- New `archive/matrix/once.rs` (`plan.rs` stays at 266 lines): `pub enum ReadMatrix { Built { day: Box<MatrixDay>, planned: usize }, Planned(Box<MatrixPlan>) }`, with `heap_bytes()` and `build()`, and `pub fn open_matrix_day(files: MatrixDayFiles, symbols: &[String], columns: &[Column], room: usize) -> Result<ReadMatrix, DayError>`.
- One segment: stream once with `scan_matrix_stream` into the scan and a projection of the asked symbols' cells. Take row positions from the header on the first visit; drop the projection on a timestamp that does not rise, or when `room` is used up (as `Projection::record` does, `chain/once.rs:104-117`). Merge with `segment::merge_segments` (no I/O). If the projection survived and its frames equal the scan's kept frames, return `Built`; otherwise `Planned`, reusing the scan just taken (split `plan_matrix_day` into scan and `plan_of`).
- **Room:** `day_budget_bytes − chain.heap_bytes()`. Today the matrices are only planned, with no cells, when `within_budget` sums the sources (`clock/sources.rs:215-217`); a full room for each source could hold chain and matrix cells together before the sum refuses. With the remaining room the peak is today's or lower.
- Callers: `clock/sources.rs:211-225`, `store/day_source.rs:113-158`, `archive/matrix/day.rs:50`; and `store/day_source.rs:99` takes `open_day` with the budget.

**Ownership.** The projection is a local of `open_matrix_day`; the built `MatrixDay` moves into `SourceDays.matrices`. Nothing is held between passes because there is one.

**Tests first** (new `tests/unit/core/archive/matrix/once.rs`, modelled on `tests/unit/core/archive/chain/once.rs`, which compares `open_day` with two passes):
1. `a_one_segment_day_is_built_in_one_pass_and_equals_two_passes`, on the STOCKS and INDICES_FnO fixtures (`tests/fixtures/matrix/`, copied with `copied` for the count): `ReadMatrix::Built`, field-equal to `plan_matrix_day(..).build()`, and each segment's `decodes()` is 1. `MatrixDay` derives only `Debug` (`archive/matrix/day.rs:26`): add `PartialEq`.
2. `a_day_with_two_segments_is_planned`.
3. `a_repeated_second_falls_back_to_the_plan`.
4. `a_day_past_its_room_is_planned_and_holds_no_cells`.
5. `tests/unit/core/store/day_source.rs`: `a_stored_matrix_that_fails_reads_the_archive_in_one_pass` and `a_stored_chain_that_fails_reads_the_archive_in_one_pass`.

They first fail to compile, so each is proven once by breaking the code by hand: 1 and the matrix test in 5 by making `open_matrix_day` always return `Planned` (they then fail on their `matches!` and counts); 2, 3 and 4 each by removing the check it names (one segment, a rising timestamp, the room) once; the chain test in 5 by putting `plan_day(..).build()` back at `store/day_source.rs:99`.

**Same bytes:** `golden_matrix.rs`, `matrix*.rs`, `named_reads.rs`, `store/day_source.rs`, `clock/sources.rs`, unchanged. **Memory:** the same or lower; one symbol on STOCKS is 4 legs × a few columns × about 22,500 frames, under 1 MiB (estimate). **Blast radius:** low to medium (archive, clock, store). **Journeys:** none known; `journey.spec.ts`. **Who:** cloud; local re-measures R3 and R8.

## T7 to T10: one pass that holds every trial of a per-second sweep

**Read again today.** `jobs/sweep.rs:226` → `TrialSource::run` → `trials::run_trials` (`trials.rs:66`) loops over waves (`:92`) and calls `simulate_wave` (`:116`) and `settled` (`:117`, embargo reruns) per wave. Each pass:
- builds a new `RunSource` and `Clock` and decodes every run day (`days.rs:107,114`; `clock/sources.rs:198-240`), with two or three folder listings a date;
- decodes NIFTY again a day for VIX on every BANKNIFTY, SENSEX or FINNIFTY sweep (`days.rs:115-122`), by design, and each named VIX origin (`days.rs:123`);
- reads run days' headers (`session.rs:34,47`), and when any trial warms, the header of every archived day of the underlying before `date_to + 1` (`walk.rs:135-139`, `backtest/expressions.rs:61-81`), then opens K warm days synchronously (`warm.rs:20-40`: a one-date `Clock` a warm date, waited on at once);
- reopens prior-range windows (`walk.rs:183`, `window.rs:65-112`);
- reruns the wave's shortened trials as whole passes until none is shortened (`purge.rs:90-147`).

**Wave size** (`trials.rs:33-50`): w = ⌊64 MiB ÷ (C × (F + 1) × 1 KiB)⌋, clamped to [1, T]. C is the calendar span (`trials.rs:87-88`), F = 2 × cycles × Σ legs (1 + max re-entries).

| Document | C | w | Waves for 200 trials |
| --- | --- | --- | --- |
| 4 legs, no re-entry (F = 8) | 365 | 19 | 11 |
| same | 730 | 9 | 23 |
| 2 legs × 3 re-entries, overall re-entry 2 (F = 48) | 365 | 3 | 67 |

**Cost.** Each extra pass decodes the range again (0.43 s a NIFTY day, measured in D62). The decode runs on the prefetch thread while the trials step (`clock.rs:111-116`), so wall time saved is about Σ max(0, decode − step) plus the synchronous warm and window opens. CPU is saved in full, which matters on a shared 8-core `beonedge`. The local session measures both (R6).

**What a trial holds** (`Runner`, `runner.rs:36-60`). Finished rows accumulate in `Runner.out: Simulated` (`days.rs:27-46`) at `close` (`runner.rs:188-222`) and `left_out` (`:91-107`), append-only, written by `write_trial` (`write.rs:22-36`) after the whole range and every purge round. Trials never write `events`, `brokerage_orders` or `entry_ivs` (`write.rs:29-34`; only `write_run` does, `:64-69`), yet keep them all; of events they read only `CROSS_FIRED`, `DECISIONS_RESUMED`, `DECISIONS_HELD_TO_CLOSE` (`record.rs:94-140`) and `HOLDING_UNCLOSED` (`purge.rs:21-36`). Between the stages of a day every trial of the wave holds its open `DayRun` (`walk.rs:241-251`): its `seconds` vector alone is about 22,500 × 8 B ≈ 180 KB (estimate 150 to 200 KB a trial with the rest).

**Memory the job's model does not count** (2 × 160 MiB + 64 MiB): a third day during warm-ups (`warm.rs:27-39`), every trial's open `DayRun` between stages, `WavePricing`'s per-frame slots allocated every day for waves of two or more (about 1.8 MB, estimate, `wave_pricing.rs:45`), and the VIX-only NIFTY day. The allocator bake-off on the test stack measured a 5-thread per-second sweep's peak anonymous memory at 540 MiB under mimalloc (2026-12-19, [containers-and-deployment](../../../../manual/containers-and-deployment.md)).

### T7: waves sized by trading days and measured bytes; run days and warm dates once a sweep

**Change.**
- `pub(super) fn run_days_of(input, document) -> Result<RunDays, RunError>`: the choice `days.rs:102-105` makes, moved out. `run_trials` calls it once and sizes waves with `days.dates.len()`, not the calendar span. `RunDays` gains `Clone` (its parts already clone).
- `simulate_wave` and `walk_wave` take the run days and the warm dates from their caller instead of working them out (`days.rs:102-105` in `simulate_wave`, `walk.rs:135-139` in `walk_wave`). `run_trials` works them out once a call (a plain sweep, or one walk-forward window), the warm dates only when a trial warms, as today, and hands every wave and every `purge::again` a clone of the `RunDays` (BTreeMaps of dates, KB); `simulate`, a single run, works them out as today. Whether they travel as `Wave` fields or arguments is the builder's choice; candle and hybrid walks, which build their own `Feed`, work them out as today.
- **Why the bytes cannot change with the wave's size.** A wave takes its days, sources, VIX and warm dates from its first document (`days.rs:90-123`, `walk.rs:135-139`) and its chain carries the union of its trials' columns (`backtest/matrix.rs:230-237`), on which the day budget is checked (`clock/sources.rs:215-217`). A sweep's parameter values (numbers, and enum choices such as an option's side, a future's slot or the decision bars) change none of these: the columns depend on the legs' count, bar series and expression text (`spec/series.rs:196-212`). A number can change whether a trial warms (an indicator's lookback), and a wave hands its warm dates to every runner when any trial warms (`walk.rs:131-139,168`); T8's `a_wave_with_one_warming_trial_writes_what_each_own_run_writes` guards that. So which trials share a wave changes no trial's results; T7's file-by-file test and `determinism.rs` guard it.
- `chain_dates` (`backtest/expressions.rs:61-81`) takes the run days' headers for in-range dates where `RunDays` holds them and reads headers only for earlier days, so an in-range day's header is read once a sweep, not twice a wave.
- `STATE_ROW_BYTES` (`trials.rs:16`) is set from M0's R5: the change in `VmHWM` between the one-day and the whole-range run, over the rows added, an upper bound. The local session gives the figure and its command before T7 starts; the commit body repeats it.

**Tests first** (`tests/unit/core/backtest/trials.rs`):
- `a_sweep_sizes_its_waves_by_the_ranges_trading_days`: a re-entry-heavy document, 5 trials over the examples' 2026-10-19 to 10-28 (`tests/fixtures/examples/INDICES/NIFTY`, 7 trading days, C = 10). Assert the largest `trials_running` equals `wave_size` for 7 days and each NIFTY file's `decodes()` equals ⌈5 ÷ that size⌉, which is 1. Choose the re-entry counts for the constant T7 sets, so that 7 days give one wave of 5 and 10 days give two; at 1 KiB a row, 4 legs × 20 re-entries with overall re-entry 10 (F = 1,848) do: 5 a wave against 3. Fails today: 3 a wave, 2 waves, 2 decodes.
- `a_trial_writes_every_file_its_own_run_writes_with_the_same_bytes`: `determinism.rs`'s `files_under` over every file a trial writes, against the run's file of the same path. Passes today; it guards T8 to T10. If a file differs today, report it; never narrow the list.
- `tests/unit/core/backtest/usable_days.rs`, `a_warming_sweep_reads_each_days_header_once`: `headers` 1 per in-range day over the whole sweep, and the warm dates equal today's. Fails today with 2 a wave (the run days and the warm dates each read it).

**Memory:** state per wave unchanged in kind; more trials a wave inside the same 64 MiB. **Blast radius:** `trials.rs` (about +40 lines), `days.rs`, `walk.rs`, `purge.rs`. **Journeys:** `sweepSetup.spec.ts`. **Who:** cloud; local measures R5 first and re-measures R6.

### T8: a day's open and close fused when no trial warms

**Change.** In `walk.rs:238-252`, when `!runners.iter().any(Runner::warms_today)`, run `each(&mut runners, threads, |r| { r.open(..)?; r.close(stop, final_day) })`; otherwise keep the three stages. `Runner::warms_today` is exactly `open`'s condition: `!self.warmed && self.warm.is_some() && !on_candles` (`runner.rs:164-170`). Each runner's order of operations is unchanged, and runners share no mutable state beyond `WavePricing`'s write-once cells, so results cannot change. At most `threads` `DayRun`s are alive at once instead of every trial's. Candle, stock and hybrid runs share `walk_wave`; their goldens guard them.

**Tests first.** `tests/unit/core/backtest/trials.rs`, `a_wave_with_one_warming_trial_writes_what_each_own_run_writes`: two trials, one with a multi-day indicator, bytes equal each own run's. Passes today; prove it by fusing unconditionally once (the warming trial then misses its warm-up and its fills differ).

**Memory:** lower: open `DayRun`s from w to `threads` (estimate 150 to 200 KB each). **Blast radius:** `walk.rs`, `runner.rs`. **Journeys:** `sweepSetup.spec.ts`, `candleDay.spec.ts`. **Who:** cloud; local re-measures R1, R4 and R6.

### T9: trials keep only what a trial reads

**Change.** `Wave.keep_equity: bool` becomes `Wave.keep: Keep { equity: bool, run_files: bool }`. With `run_files: false`, `Runner::close` stops extending `brokerage_orders` and `entry_ivs` (`runner.rs:220-221`), and a runner keeps only events whose kind is in `TRIAL_EVENT_KINDS: [&str; 4]`, a constant in `record.rs` beside the kinds it reads, at every place it pushes one (`runner.rs:92,100,130,182,217`, `walk.rs:203`). The base view never reads these (`base_view`, `run.rs:204-246`, takes fills, trades, days, path, floors, special days and session DTE). Per-second trials (`trials.rs:101`) pass `run_files: false`; runs and candle, stock and hybrid walks (`days.rs:76`, `candle_run.rs:304`, `candle_stock.rs:76`, `hybrid.rs:121`) pass `true`, so nothing a run writes changes, and a candle trial keeps the events its fill marks read (`candle_run.rs:157-168`).

**Tests first.**
- `tests/unit/core/backtest/trials.rs`, `a_trial_keeps_no_rows_only_a_run_writes`: a trial's `Simulated` holds no `brokerage_orders`, no `entry_ivs` and only the four event kinds. Fails today.
- `tests/unit/core/backtest/cross_gaps.rs`, guard `a_trials_run_record_names_the_crosses_its_run_names`: the trial's `run.json` equals the run's. Prove it by leaving `CROSS_FIRED` out of the constant once.

**Memory:** lower per trial, by its events and orders (unmeasured). **Blast radius:** `days.rs`, `runner.rs`, `trials.rs`, `record.rs`. **Journeys:** `sweepSetup.spec.ts`. **Who:** cloud; local re-measures R6.

### T10: rows spilled per trial per day; one pass sized by live state

**Change.**
- New owned type in `backtest/spill.rs` (estimate 150 to 200 lines):
  ```rust
  pub(super) struct RowSpill { path: PathBuf, fills: u32, trades: u32 }
  pub(super) struct DayRows { pub fills: Vec<Fill>, pub trades: Vec<Trade>, pub days: Vec<DailyRow>, pub path: Vec<Stretch> }
  impl RowSpill {
      pub(super) fn create(trial_folder: &Path) -> Result<Self, RunError>;
      pub(super) fn append(&mut self, rows: DayRows) -> Result<(), RunError>;
      pub(super) fn written(&self) -> (u32, u32);
      pub(super) fn read(self) -> Result<DayRows, RunError>;
  }
  ```
  - `create` makes `.rows.spill` in the trial's folder. `append` writes one frame a table, `[tag u8][len u64 LE][Arrow IPC stream]`, from the existing `Table::columns`, opening, appending and closing the file each day so no descriptor stays open per trial. `written` gives the fills and trades already spilled. `read` consumes the spill: every frame in order through `Table::rows`, then the file is removed.
  - Arrow's IPC writer needs `features = ["ipc"]` on `ssp-core`'s `arrow` dependency (`crates/ssp-core/Cargo.toml:9`); `ssp-app` and `ssp-feed` already enable it, so `Cargo.lock` does not change.
  - Held, not spilled: the four event kinds (T9), `floors`, `rows`, `left_out`, `special_days` and `session_dte`, which grow by a fill or a day and are counted in `LIVE_TRIAL_BYTES`.
- **`Runner`** gains `spill: Option<RowSpill>`, owned, no lifetime. At the end of each date (after `left_out` or `close`), `walk_wave` calls `runner.spill_day()`, which `std::mem::take`s the four vectors into `append`. Fill and trade numbering moves from `self.out.fills.len()` and `trades.len()` to spilled + held, at `runner.rs:97`, `:148` and `:149`. `Wave` gains `spill: Option<&'a [PathBuf]>`, the trial folders; runs, candle and hybrid walks pass `None`.
- **After the pass, in `run_trials`:** with an embargo, read each trial's spill in index order, one trial at a time, run `purge::spanning` on it and keep only the shortened trials' ends and each trial's first-pass trade count (`entered`, `purge.rs:126`, from `written()`); `spanning` reads `days`, `fills`, `trades` and the held `HOLDING_UNCLOSED` events (`purge.rs:55-80`), so only `path` may be skipped there. Rerun every shortened trial together in one pass with fresh spills, until none is shortened. Then for each trial in index order read, `labelled_view`, `record`, `write_trial`, `done`, and drop. Peak at the end: one trial's rows and its base view (estimate 2 to 6 MB).
- **Pass size:** `(WAVE_BUDGET_BYTES / LIVE_TRIAL_BYTES).clamp(1, T)`, no longer multiplied by days. `LIVE_TRIAL_BYTES` is measured by the local session after T9 lands: the heaviest known strategy as a sweep of 1 trial and of 64 trials over two days, all in one wave; (VmHWM₆₄ − VmHWM₁) ÷ 63 bounds a trial's live state. The constant is that figure with the builder's margin, recorded under "Decided" with the command.
- **Why a spill and not a streamed parquet:** `write_table` writes one `RecordBatch` (`results/table.rs:33-46`); day batches into an open `ArrowWriter` change page and row-group boundaries. The spill keeps one final `write_table` per file, exactly as today.
- **Kept as today:** `stop` is checked per day (`walk.rs:188,209`), in clock waits and in the warm walk. A stopped trial's spill sits in its `.partial` folder, which `PartialFolder`'s `Drop` removes. A killed process runs no `Drop`: its spills stay on disk until the job's retry, whose `PartialFolder::replace` (`jobs/sweep.rs:81`, `results/folder.rs:26-33`) removes each leftover folder before the pass starts. `done(index, summary)` is called once per trial with the same stored summary (`report_of`, `jobs/sweep_files.rs:24-31`, keeps the metrics and `days_total`; `days_opened_cold` and `largest_day` change with the pass but are not stored), so the trial ledger is unchanged. The walk's progress P&L (`walk.rs:262-272`) reads `runner.out.days` only for a single runner, and `run_trials`'s progress drops it; runs, which pass no spill, keep it whole. `TrialProgress.trials_running` is the pass size; `trials_done` stays flat until the end (decision 3). The clock's prefetch invariant (`clock.rs:109-116`) holds: every runner releases the day before the next `next_day`.

**Ownership.** Each runner owns its spill. Rows move from the runner into `append` and are dropped once encoded; `read(self)` hands them back owned. Nothing borrows across days.

**Tests first.**
- `tests/unit/core/backtest/spill.rs` (new): `a_spill_reads_back_every_row_it_was_given_in_order` (`None` and `Some`, i128 bounds, `regime_labels`, `InstrumentKey`, three days) and `a_read_spill_leaves_no_file`. New code: break `read` once by hand.
- `tests/unit/core/backtest/trials.rs`: `a_sweep_of_many_trials_decodes_each_day_file_once` (the T7 document, 12 trials). After T7, waves of 5 give 3 decodes a file (⌈12 ÷ the T7 wave⌉); after T10, 1.
- Same file: replace `a_wave_holds_what_fits_the_budget_and_never_less_than_one_trial`, which asserts the old formula, with `a_pass_holds_what_fits_the_budget_whatever_the_ranges_length`. Say in the commit that the old test encoded the estimate being replaced (rule 12).
- `tests/unit/core/backtest/purge.rs`: `a_purges_rerun_decodes_each_day_once_per_round`, on `Bench::holds("steady")` copied with `copied`, 3 trials. Fails today with a rerun per wave under a heavy document.
- `tests/unit/core/backtest/progress.rs`: keep `a_one_wave_sweep_names_its_running_trials_to_its_last_day_then_counts_them_done` as the progress guard.
- `tests/integration/app/sweep_job.rs`: no `.rows.spill` survives in a finished trial folder, nor after a stopped job.
- Unchanged guards, all under `tests/integration/app/`: `sweep_job.rs`, `sweep_trials.rs`, `walk_forward.rs`, `walk_forward_held.rs`, `runs_hybrid_sweeps.rs` (the ledger, the folders, `results_bytes`).

**Same bytes:** the goldens, `determinism.rs` and T7's file-by-file test; locally, R6's trial-folder `sha256sum` list equals M0's.

**Memory against today:**

| Term | Today (wave of w) | After T8 to T10 (pass of T) |
| --- | --- | --- |
| Days | 2 × ≤ 160 MiB (117.9 measured, D5), plus a warm day | the same |
| Finished rows | w × a trial's rows (≤ 64 MiB by the estimate) | 0 while walking; one trial reloaded at the end |
| Open `DayRun`s | w between stages | `threads` |
| Live state | w × live | T × live, capped by `LIVE_TRIAL_BYTES` |
| `WavePricing` | about 1.8 MB a day plus Greeks asked by w trials | the same base; Greeks asked by T trials |
| Disk | none | a trial's rows twice (spill, then parquet), the spill removed before `finish` |

The re-measure on the test stack must stay inside its 1,024 MiB builder budget, and the live stack's 384 MiB a job, before any live deploy.

**Blast radius:** `trials.rs`, `walk.rs` (293 → about 315), `runner.rs` (266 → about 300), `days.rs`, `purge.rs`, new `spill.rs`. The app changes nothing outside tests. **Journeys:** `sweepSetup.spec.ts`. **Who:** cloud; local measures `LIVE_TRIAL_BYTES` before it and re-measures R6 and R8 after.

## Only if measured

### T24: one listing per run (`DayIndex`); store metadata once a date

**Read again today.** Per pass: `run_days` lists every index folder with a `stat` an entry (`archive/layout.rs:269`) and reads a header per in-range day (`session.rs:34,47`); `matrix::archived_dates` lists three roots (`matrix.rs:260-279`); `usable` lists and reads a header per window date (`prior.rs:84-95`). Per opened date, on the prefetch thread: `chain_day_files` lists the whole underlying folder (`archive/layout.rs:208-219`, through `files_of_day`, `archive/chain/plan.rs:58-69`), `matrix_day_files` the matrix folder (`archive/layout.rs:221-231`, through `matrix_files_of_day`, `archive/matrix/plan.rs:62-73`), and `RunSource::held_on` lists again for a source that is optional (`run_source.rs:30-44`). With the store, each located source opens the catalogue, reads the index and `day.json`, stats every segment and touches `day.json` (`store/day_source.rs:28-42`, `store/catalog.rs:48-64`, `:110-133`), once per source per date. Cost: estimated at seconds a run; sub-millisecond a store source.

**Change.** A `DayIndex`, an owned listing of each folder the run reads plus the traded underlying's `IndexDay`s, built once and handed to `RunSource` as `Arc<DayIndex>` (it crosses the prefetch thread); `Sources::open_files(date, files)` beside `Sources::open`. `StoredSources::open` opens one `Catalog` and reads the index and the day manifest once per date, with one `Pin` a date shared as `Arc<Pin>`. Keep `verify_segment_set` (`store/publication_files.rs:37-63`): it is the store's check against a changed archive.

**Tests first.** `tests/unit/core/backtest/usable_days.rs`, `a_run_lists_each_archive_folder_once`, with a listing counter in `layout::entries` on T1's pattern. **Memory:** under 1 MB. **Blast radius:** medium (`archive/layout.rs`, `clock/sources.rs`, `backtest/run_source.rs`, `backtest/session.rs`, `store/`). **Who:** cloud, only if R1 and R6 after T10 show listings in the profile.

### T25: warm-up bars kept after a gap; warm days through the store

**Read again today.** `Runner::left_out` and `walk_on` set `warmed = false` (`runner.rs:87,126`), as SPEC-21 requires. The next `open` warms again (`runner.rs:164-170`), and `walk.rs:247-248` walks the warm dates newest first: the days the clock walked just before the gap, opened again through one-date clocks with no prefetch (`warm.rs:20-40`). Up to K opens a gap a pass. Warm days are always read from the archive (`warm_sources_at`, `backtest/expressions.rs:130-150`), even in a store-backed run.

**Change.** A pass-owned `KeptBars`: `VecDeque<(Date, BTreeMap<(PriceSeries, Timeframe, Time), Vec<Bar>>)>` (`view::series::PriceSeries`, `view::bars::{Timeframe, Bar}`, the types `track_bars` and `seed_bars` take, `view/series.rs:190-195,271`) of the last K walked days, filled at each date's end from the open day with the code `WarmWalk::take` runs (`view/warmup.rs:91-113`, extracted as `prior_bars(day, tracks, cutoff, close)`). K is what the first warm-up read (`WarmUp::read_days`). Keyed by track, not trial, and lent as `&KeptBars` inside the warm stage's scope. A per-trial ring would cost about 1 MB a track-day of 1-second bars (estimate). The warm-up report must come out as today's: `WarmUp`'s read and refused days (`view/warmup.rs:9-13`), which `warm_end` turns into events, so a warm date the clock could not open is recorded as refused with the open's own error, as the warm walk records it (`view/warmup.rs:77-83`). Separately, warm days read through the store when the run has one.

**Tests first.** `tests/unit/core/backtest/warm.rs`, `a_warm_up_after_a_left_out_day_decodes_no_day_the_run_already_walked`: the examples' NIFTY days plus a written BANKNIFTY day on 2026-10-27 (archived, NIFTY-less, so left out), an indicator needing more than a day of bars. Fails today (the days before the gap decode twice). Guards: a run from 10-28 gives the trades the long run gives after the gap; `warm_report.rs`, `usable_days.rs`, `hybrid_seam.rs`, `prior_range.rs`. **Who:** cloud, only if M0's runs show gaps (left-out days inside a range).

### T26: embargo reruns from a checkpoint

**Read again today.** After T10, each settle round is one rerun pass over the whole range for the shortened trials (`purge.rs:90-147`); each walk-forward window is one pass (`jobs/walk_forward.rs:79-126`), anchored windows rereading days [0, bₖ).

**Change.** `check_embargo` fails any hold longer than the embargo (`sweep/purge.rs:21-31`), so a trade open at a range's end entered in its last `embargo` sessions. A ring of `embargo` day-start checkpoints per trial (live state and spill offsets) lets a rerun start there. It needs `Clone` on the live state; `Carried` (`sim/carry.rs:14`) and `Strategy` (`spec/strategy.rs:120`) derive only `Debug`. Memory: T × embargo × live state, counted in the pass budget. Sharing windows across a walk-forward needs the out-of-sample start to wait for the in-sample best mid-pass: flagged only.

**Tests first.** `a_rerun_from_its_checkpoint_writes_what_a_full_rerun_writes`, which fails to compile first; prove it by restarting from the checkpoint one day later once (the rerun then misses a day). Guards `purge.rs` (`a_purges_reruns_never_take_the_waves_days_back`, `a_btst_exit_purges_by_leg_and_key`), `tests/integration/app/walk_forward.rs`, `walk_forward_held.rs`. **Who:** cloud, only if a BTST or positional walk-forward's job time after T10 shows the reruns dominate.

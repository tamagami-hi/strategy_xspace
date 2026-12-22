# E27, part 4: caching for similar runs

Read [the README](README.md) first. Line numbers are at `1239c9b`. This part answers the operator's "caching for similar runs" with what exists, one task (T3), one local step, and what is recorded for later. It replaces the build order of the cloud agent's [trial-result cache plan](../../trial-result-cache.md), which is not built now ((b) below).

## (a) The replay store: the cross-run cache that exists today

**What it is.** Store v2 under `SSP_CACHE_DIR`: each source-day in columnar blocks, zstd level 1, with a key table a day (E9). A NIFTY day opens from it in 0.285 s against 0.43 s from the archive (B2's `b2-store` report and D62, both measured on `beonedge`). It is built from the archive and can always be rebuilt (rule 4).

**Who reads it.**
- Per-second builder runs and sweeps, when the app has `SSP_CACHE_DIR`: `jobs/builder_tables.rs:95-101` (`store_of`, `allow_untrusted` from the run's `include_untrusted_days`) → `RunInput.store` → `backtest/run_source.rs:47-59`, every date through `StoredSources::open`. The VIX clock (`backtest/vix.rs:60-66`) and named VIX sources (`backtest/expressions.rs:297-304`) take it too.
- Candle runs and candle trials never do (`jobs/sweep_source.rs:94`, `store: None`).

**A date is read from the store only if all of these hold:**
1. The store's index lists the date. Transcodes are queued only for **new dates** after a market scan and for late sources, and only while the admin setting `cache_budget_gib` is set (`jobs/transcode.rs:190-213`, the check at `:198-200`), or by hand from Admin → Storage (`POST /api/v1/admin/store/transcode`). Older dates are not in the store unless someone queued them.
2. Eviction has not removed the day. The budget evicts the least recently replayed day, and builder reads count as replays (`store/read.rs:72`). So a budget smaller than a sweep's range evicts days the sweep comes back to, as any cache does under a sequential walk: to help sweeps it must hold the whole per-second range.
3. The source is in that day's manifest.
4. `verify_stat` matches the archive's size and mtime.
5. The day is not `axis_untrusted`, or the run allows untrusted days.
6. The stored plan has the run's columns (a transcode writes every column, `&WIRE_ORDER`, `store/transcode.rs:95`).

**A miss falls back to the archive silently** (`store/day_source.rs:32`, `Ok(place) => place?`; an untrusted day the run does not allow returns at `:33`, silently too). A refusal logs a warning (`:45-50`). The per-day truth is in `daily.parquet`'s `data_source`, `store` or `archive` (`backtest/finish.rs:123-127`), which nobody reads at a glance.

### T3: a run that reads the archive while a store is given says so

**Change.**
- `RunSummary` (`backtest/input.rs:264-274`) gains `archive_days: Option<u32>`: `None` when the run had no store; `Some(n)`, the per-second days whose `data_source` is `Archive` while `input.store` was `Some`. Worked out where each summary is made (`backtest/run.rs:54`, `trials.rs:140-150`, and `candle_run.rs:170`, where a hybrid run's summary is made: its per-second days read the store too, `hybrid.rs:94`; a candle-only run has no store and gives `None`) from `simulated.days`: no new read. `candle_run.rs` is at 398 lines: one more line keeps it under 400, more splits it (rule 14).
- Its readers (rule 15): the `builder_run` job (`jobs/builder.rs`, `attempt`) logs one line when `n > 0`, `tracing::info!("run {id}: {n} of {days} per-second days read from the archive; the replay store held none of them")`; a sweep logs once, from its first finished trial (every trial reads the same days); `check run`'s report prints `archive_days`.
- **A log line, not an event:** an event would change `events.parquet` and every golden. The per-day answer is already stored.

**Tests first.**
- `tests/integration/app/check_run.rs`, `a_run_over_a_store_missing_a_day_names_it`: a `check run` with `--cache` holding one of the examples' two days reports `archive_days` 1; one holding both reports 0; no `--cache` reports none. Fails to compile first; prove it by counting the store's days instead, by hand.
- Guards: every golden (no stored byte changes), `tests/unit/core/store/day_source.rs`.

**Memory:** none. **Blast radius:** low (`backtest/input.rs`, `run.rs`, `trials.rs`, `candle_run.rs`, `jobs/builder.rs`, `jobs/sweep.rs`, `check_run.rs`, `check_run_report.rs`). **Journeys:** none. **Who:** cloud; local reads R9 and the app's log after a run.

### The local step: fill the store, test stack first

1. Read `GET /api/v1/admin/storage`: the days held per source, the budget, each disk's free space (R9).
2. On the test stack, set `cache_budget_gib` (`PUT /api/v1/admin/storage/budget`) to hold every per-second date. Two days of every source stored in 0.337 and 0.356 GB (B2, store v1, measured 2026-11-04; v2 not measured), so the per-second range is about 0.35 GB a date (estimate; the date count comes from the scan's records). On live the budget is the operator's (rule 7, decision 5).
3. Queue the dates not held with `POST /api/v1/admin/store/transcode`, in chunks, after the close. A transcode's `VmHWM` was 91.0 MiB of its 96 MiB job (B2); STOCKS is the slowest, six passes over its 5.8 GB day.
4. Re-run R1 and R6 through the test stack's app (not headless: a stored day's read touches its `day.json`, `store/budget.rs:38`). Expect `data_source` `store` on every day, everything else byte-identical, and record the wall and CPU time against the archive-backed M0.
5. Write the figures in the E27 report. If the store holds the range and the times drop, propose the live budget to the operator with the measured size.

## (b) The trial memo: not built now

The trial-result cache plan proposes a Postgres row per finished trial, keyed by a hash of its inputs, reusing the folder on a hit. **It is not built now**, for three reasons checked against the code:

1. **The key as planned misses after every close.** Its `market` part hashes the market and minute rows a run is given. The market scan appends each closed day to the underlying's files (`market_table/rows.rs:247-265`, `minutes.rs:249-265`), and every builder job reads its underlying's whole files (`jobs/builder_tables.rs:103-111`). So every lookup after the next close misses.
2. **The admin tables are given whole.** `sessions`, `lot_sizes`, `charges`, `holidays` and `risk_free_rates` select every row (`db/tables.rs:43`, `:217`, `:257`, `:99`, `:125`), as do `tick_rows` and `freezes` (`db/tick_sizes.rs:71`, `db/freeze_rows.rs:41`). The daily lot refresh adds a row whenever any of about 220 underlyings changes, so a NIFTY run would miss on a stock's new lot.
3. **The engine's source changes at most releases.** `ssp_core_version` is `CARGO_PKG_VERSION` (`backtest/run.rs:300`), which dev images keep across builds, so it cannot be the engine part; a hash of the source empties the cache at every engine change. Measured on 2026-12-22 with `git diff --name-only <a> <b> -- crates/ssp-core/src | wc -l`:

   | Step | 1.0.0..1.0.1 | 1.0.1..1.1.0 | 1.1.0..1.2.0 | 1.2.0..1.3.0 | 1.3.0..1.4.0 | 1.4.0..1.4.1 | 1.4.1..1.5.0 |
   | --- | --- | --- | --- | --- | --- | --- | --- |
   | `ssp-core/src` files changed | 0 | 40 | 17 | 10 | 2 | 0 | 23 |

   The cache would have survived 2 of 7 steps.

Also: nobody has measured how often exact repeats happen; the plan's manifest of opened files misses files that are **absent** (a late file turns a `NoData` day into a traded one without any opened file changing: `run_days` lists every underlying's folder, `backtest/session.rs:32-68`); and the content check it relies on does not exist (`ScanRecord` holds no per-file hash, size or mtime, `scan/mod.rs:69-81`).

**The repeat-count query.** The local session runs it read-only on live's database, with the operator's go (decision 6), beside the total. It extends the review's query with `bar_timeframe`, `candles`, `benchmark_sharpe` and `kind` (columns from migrations 0001, 0006, 0013), and with `owner_id`, because the key below holds the owner, so equal rows are a tighter upper bound on hits (data and rows may have changed between the runs). The fresh start (`migrations/0024_fresh_start.sql`) deleted every run, so on live the query sees only the runs since it:

```sql
select owner_id, kind, strategy_id, strategy_version, date_from, date_to, data_mode,
       bar_timeframe, coalesce(candles::text, '') as candles, fill_model, fill_delay_seconds,
       brokerage_plan_id, capital_paise, benchmark_sharpe, include_untrusted_days,
       special_sessions, coalesce(parameters::text, '') as parameters,
       count(*) as runs, sum(extract(epoch from finished_at - started_at)) as seconds
from runs where status = 'done'
group by 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17 having count(*) > 1
order by seconds desc limit 30;

select count(*), sum(extract(epoch from finished_at - started_at)) from runs where status = 'done';
```

**When to revisit.** After T7 to T13, T4, T5 and T17 have landed and a listing exists (T24); once `ssp-core/src` has stayed unchanged across at least two releases; and only if the query shows exact repeats are a real share of builder time. Start then with sweeps and walk-forwards, where repeats are likeliest.

**The corrected key, recorded for later** (built in `ssp-core` as `backtest/run_key.rs`, `pub fn run_key(input: &RunInput<'_>, extras: &Extras<'_>, listing: &DayListing) -> RunKey`, destructuring `RunInput`, `AdminRows`, `RunFields` and `Extras` with no `..`, so a new field fails to compile until it is placed):

| Part | Hashed | Why |
| --- | --- | --- |
| engine | a hash made by an `ssp-core` `build.rs` over every `crates/ssp-core/src/**/*.rs`, `Cargo.lock`'s external packages (name, version, checksum; workspace members left out) and `rust-toolchain.toml`'s channel, emitted as `SSP_ENGINE_SOURCE` | the image has no `.git` (`.dockerignore:1`); "the last commit that touched code" counts `ui/` and `python/`; per-module hashes are a guess (`calendar/session_dte.rs` imports `margin`) |
| document | canonical bytes of the resolved document (the plan's §2.4) | |
| run | every `RunFields` field, the `StrategyVersion` (in `run.json` and `view.json`), `Extras.accepted`, `Extras.embargo` | the plan left out the last three |
| rates | every `risk_free_rates` row | `view.json` stores them all (`backtest/run.rs:221-228`) |
| sessions, holidays, charges | the rows of the traded underlying's exchange; sessions dated inside the range | rarely edited |
| lots, ticks, freezes | the traded underlying's rows | the refresh adds a row only on a change |
| brokerage | the run's plan rows | already the run's only |
| market and minute rows | the underlying's rows dated `≤ date_to` | the engine reads only rows before each run day (`spec/run_market.rs:305-310`, `market_table/minutes.rs:215-233`); this removes the daily miss |
| catalogue | the traded underlying's catalogue entry | the scans decide refusals; candle catalogues stamp "now" (`jobs/builder_work.rs:89`) |
| listing | every file (relative path, size, `mtime_ns`) in the folders the document reads, dated `≤ date_to` | covers absent and late files; replaces the post-run manifest |
| store presence | the dates the store holds for those sources, `≤ date_to` | `data_source` differs otherwise, so the bytes would |
| owner | the owner's id | as the plan |

**On a hit:** link the files into the new run's `.partial` folder; rewrite `run.json` and `view.json` from their structs with the new run's `strategy` and `ssp_core_version` (a `RunRecord` has no run id, name or created time to rewrite, `backtest/run.rs:268-301`); never link the old run's adjustment views or market-read outputs; count the run at full size for quotas; record the trial in the ledger exactly as a run is today (an identical rerun already counts twice, `db/trials.rs:17-50`; counting once a key would change what PBO and the deflated Sharpe mean, the operator's under rule 10).

**What a memo would save, and what it cannot.** It saves an identical rerun, a sweep re-run after grid values are added (the old trials hit), a walk-forward re-run and study loops that repeat one configuration. It cannot save overlapping but unequal ranges, any run after an engine change, or a first run. T7 to T14 cut the cost of every run, first runs included.

**Per-day reuse that already exists.** `market/daily` and `market/minutes` (spot, VIX, realised variance, ATM IV per minute) are written once per closed day and read by every job; the replay store is the per-day form of the decoded seconds. A per-day memo of **trial** results is unsafe: warm-ups, prior-day levels, positional holds and indicator lookbacks carry state across days. A stored minute table for **candle** days, as `market/minutes` is for archive days, is the alternative to T22, decided after T13 measures the profiled survey's share.

## (c) IV and Greeks: worked out, not stored

- One IV solve is 0.35 µs (the audit, measured on the cloud box in a release build over 2,000,000 solves; `beonedge` not measured). From that: a candle strategy with ATM IV and two delta legs about 0.7 ms a day, strike selection by delta over an hour about 3 ms, `black76_frames` over the whole chain about 35 ms, against about 17 ms to read a candle day (`check candles`: 8,597 files in 147.9 s under load). All but the solve and the file rate are estimates.
- **Not stored:** in Postgres about 75,000 rows a candle day, about 14 GB for NIFTY's CHAIN days before indexes (estimate), each invalidated by any rate or session edit (`rate_import` adds rows after closes); beside the candles, reading them back costs about as much as reading the candle day.
- **Shared instead:** per frame in a trial (T6a, T14) and per wave on the Close basis (T14). Per-second waves already share Mid-basis pricing (`view/wave_pricing.rs`).

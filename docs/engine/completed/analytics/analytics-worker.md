# The analytics worker: a plan

**Status: built, and moved here from `next/` at Stage B's close on 2026-11-05: B6 (`fbcafb9` to `526140e`), B7's analyses (`b480029` to `9b12e93`) and ANA-11's two asked-for analyses (`5c1011b`, `5c9574d`, `1f6cf63`); D4 (`98d774a`) pinned what reserves the child's address space and kept the report of an analysis stopped by its memory limit, measured on `beonedge`; B7's budgets are measured on `falcon` only (§7). Planned 2026-10-29 from the operator's decisions ENG-2, PY-1, PY-2 and ANA-6 ([decisions.md](../../decisions.md)) and the platform's PRJ-6 ([its decisions](../../../plans/decisions.md)); it replaces the plan for Python strategies of the same morning, which the operator withdrew ("we are not going to write python code"; the engine's Replaced table). The process model, the paths and the failure handling are the planning agent's build choices. Built so far: the package skeleton and its acceptance lines (A0, 2026-10-29); the supervisor, the child, the market-hours hold and the limits, with one analysis, the permutation test, over a run's view (B6, 2026-10-31, `fbcafb9` to `526140e`, by the `product` track; [the build log](../../build-log.md) B6, and "As built" in §4). The run analyses of §7 and their figures (B7, 2026-11-04, by the `analytics` track; "As built (B7)" in §4). A sweep's analyses (B7, `analytics`; "As built (B7)"). A walk-forward's analysis (the same). PBO's and CPCV's figures and a comparison of two runs (the same). The sign tests (`analytics`, `9b12e93`), and the attribution and the smile, each asked for (ANA-11, the `engine` and `metrics` tracks, `5c1011b`, `5c9574d`; §2).** What the analyses compute is [analytics-plan.md](../../next/analytics-plan.md); this plan is how they run: what starts them, what they read, what they write, and what stops them.

## 1. What it is

**Python is for analytics and charts only (PY-1).** After the Rust engine has executed a run's trades, the `ssp-worker` container prepares the analyses and the charts from those trades, on its own (PY-2). No user writes, uploads, edits or runs Python, and nothing in Python calls the engine: there is no SDK, no editor and no Python module of `ssp-core` (ENG-6). The worker runs one thing, the project's own package `python/ssp_worker`, on files the engine has already written.

**What stays in Rust,** so that each number has one implementation: the simulation, the fills, the charges, the slippage percentage, the filters of an adjustment, the per-run metrics and the cheap validation over a sweep's trials (the analytics plan §2 and §5, R and R-sweep). The worker computes what Rust is weak at, the W items of the analytics plan: statistical models, resampling, and Plotly figures.

| The worker never | because |
| --- | --- |
| reads the archive, the replay store or the candles | the engine writes everything it needs (§3); the container mounts only `/app/data` |
| computes a fill, a charge or a filter | an adjustment's view is written by Rust (§3), so a percentage or a VIX threshold has one meaning |
| runs while the market is open, unless the admin's hold is on | PRJ-6 (§5, D8) |
| runs a user's code | there is none (ENG-2) |

## 2. What starts an analysis

An **`analysis` job** (the job kinds: `builder_run`, `sweep`, `walk_forward`, `analysis`, `market_read`, `transcode`, `registry_check`, `lot_refresh`) is queued by `ssp-app` in the same transaction that records the event:

| Event | Scope of the analysis | Its folder |
| --- | --- | --- |
| a `builder_run` finishes | the run under its **base view** (the strategy's own filters and slippage percentage) | `runs/<run_id>/analysis/base/` |
| the user applies an adjustment to a finished run (ANA-6) | the run under that view | `runs/<run_id>/analysis/<adjustment_id>/` |
| a `sweep` finishes | every trial of the sweep, with the family's trial ledger (VAL-1) | the sweep's folder, `analysis/base/` |
| a `walk_forward` finishes | the stitched out-of-sample series, each window's chosen trial and the in-sample trials | the walk-forward's folder, `analysis/base/` |
| a user asks to compare two runs | each run's base view, read in place | `analyses/<analysis_id>/`, with no `view/` of its own |
| a `market_read` job finishes (a user asked for `kind: "attribution"` or `"smile"`) | the view and what Rust worked out for it: `view/attribution.parquet`, `book.parquet` and `attribution.json`, or `view/smile.parquet` and `smile.json` ([analytics-plan](../../next/analytics-plan.md) §7) | `runs/<run_id>/analysis/<adjustment_id\|base>-attribution/` or `…-smile/` |

Paths are under `/app/data/users/<user_id>/` ([data-model](../../../plans/next/data-model.md) §3). **A user may also ask for an analysis** of a finished run, sweep or walk-forward from its result page (one that failed, §6, or one asked for again): the same `analysis` job, the same folder, the earlier outputs replaced. **Applying the same settings twice** reuses the adjustment and its analysis (the settings are compared as canonical JSON), so nothing is computed twice. Nothing retries on its own, except a job stopped by the market's open (§5) or a lapsed lease.

The worker's `attribution` and `smile` analyses are `analyses.ASKED_FOR`: in `analyses.ANALYSES` and out of `FULL`, so each runs only when asked. Neither solves anything: every Greek and IV is Rust's (ENG-7). `attribution_inputs.read_attributed` and `smile_inputs.read_smile` read their files when they are there, checked as strictly as a view's, and a folder without them reads as it always did. A row whose parts do not add to its gross refuses the job.

**Their `view/` goes once the job is `done`** (ANA-12). `analyses.READS_MARKET` names them, and the supervisor removes the folder's `view/` after `jobs.finish` has recorded the job, since nothing later reads it: a new request reads the market again, and the routes read `report.json`, `tables/` and `figures/`. A job that failed or was cancelled keeps its `view/` until the analysis is asked for again or the run is deleted, one stopped at the open keeps it for its next attempt, and every other analysis keeps its `view/` as it always did.

A run is usable before its analysis finishes: the per-run metrics come from Rust when the run ends, and the dashboard shows the analysis's place in the queue beside them.

## 3. What it reads

**The view, written by Rust.** Before queueing the job, `ssp-app` writes the scope's inputs with `ssp-core`'s `results` module into the analysis folder's `view/`:

| File | Holds |
| --- | --- |
| `view/view.json` | the settings (`run_adjustments.settings`, or the base view's), the run's capital (ANA-7) and risk-free rates used, the sessions per year, the kept days and the days each filter removed, the strategy version, `ssp-core`'s version |
| `view/daily.parquet` | one row per session day in the run's range, kept or not, with `kept`, the reason a day was removed, and the daily table's columns ([simulator](../../next/simulator.md) §10) with the slippage percentage applied: zero P&L on a `no_trade` day and on a `filtered` day (a flat day, the analytics plan §1), the day excluded from every series on a `no_data` or `axis_untrusted` day (rule 5) |
| `view/trades.parquet` | the kept days' trades with the percentage applied and their charges recomputed, plus each trade's MAE, MFE, holding time, DTE, entry second and VIX at entry |

For a sweep or a walk-forward, `view/` holds `summary.parquet` (one row per trial, each trial a `runs` row of `kind = 'trial'`) and the path of every trial's `daily.parquet` in the family's ledger (VAL-1), read in place. Beside it are `validation.json` and each scope's CSCV and CPCV tables ([data-model](../../../plans/next/data-model.md) §3); a sweep that ended before those files existed has none of them, and a `validation.json` from before CPCV's paths has no `cpcv_paths`.

**The market table.** For analyses of the underlying (volatility clustering of the index, realised against implied volatility, regime models, the benchmark), the worker reads `/app/data/market/daily/<UNDERLYING>.parquet`, written by Rust's `registry_check` job as it registers each archived day: one row per trading day with the spot and India VIX (from NIFTY's chain file, its canonical source) at the day's first and last captured seconds inside the session, the day's realised variance of 1-second log returns (`realised_var_1s`, unannualised), and the ATM IV (the mean of the ATM call's and put's) at those two seconds. Its columns are the analytics plan's §1 (the S table); an analysis that annualises the variance states the convention it uses. A day the table does not have is a gap, never filled.

**`job.json`**, written by the supervisor (§4): the scope, the folder, the analyses to compute, and the seed (§4). The child reads nothing else; a test proves it (§8).

## 4. How it runs

`ssp-worker` runs `python -m ssp_worker`, a **supervisor**, and one **child** process per job.

**The supervisor.** Started without its configuration (`SSP_DATABASE_URL` and `SSP_APP_DATA_DIR`) it logs `worker configuration incomplete`, naming the missing variables, then `worker waiting for jobs`, and stays up (the export's acceptance lines, [architecture](../../../plans/next/architecture.md) §2); configured, it logs only `worker waiting for jobs`. SIGTERM or SIGINT stops it with exit code 0. Then:

1. It claims `analysis` jobs only, from the `jobs` table (`FOR UPDATE SKIP LOCKED`, woken by `LISTEN ssp_jobs`), at most `SSP_MAX_ANALYSIS_JOBS` at once, and only outside the market's session (§5). It renews each job's lease while it runs; a job whose lease lapses (a crashed worker) can be claimed again.
2. It removes any outputs an earlier, stopped attempt left in the folder (everything but `view/`), and writes `job.json`.
3. It starts the child, `python -I -m ssp_worker.child <folder>`, under the limits below.
4. When the child exits 0, it checks the outputs (§6), records the analysis's summary and status in Postgres, and marks the job `done`; an analysis that read the market then loses its `view/` (§2). **The job row is the truth:** the dashboard shows an analysis only when its job is `done`, so a half-written folder is never read as finished.

**The child** computes the analyses `job.json` lists, each one independently (§6), writes the outputs, and exits. It holds no database credential: it needs none, and a crash in a statistical library then cannot reach Postgres.

| Limit | How | Value |
| --- | --- | --- |
| CPU time | `RLIMIT_CPU` | `SSP_WORKER_CPU_SECONDS` |
| memory | `RLIMIT_AS` | `SSP_WORKER_MEMORY_MIB` |
| wall clock | the supervisor kills the child | `SSP_WORKER_WALL_SECONDS` |
| open files | `RLIMIT_NOFILE` | 256 |
| file size | `RLIMIT_FSIZE` | 2 GiB (-unverified: measured against a sweep of `SSP_MAX_TRIALS_PER_SWEEP` trials) |
| core dumps | `RLIMIT_CORE` | 0 |
| environment | a fresh environment | `PATH`, `HOME=<folder>`, `PYTHONHASHSEED=0`, the thread pins, `SSP_JOB_DIR` |
| working directory | `chdir` | the analysis folder |

These are limits on the project's own code, so that one heavy analysis (a 10,000-path Monte Carlo, an HMM that will not converge) cannot take the supervisor or the box down. They are not a sandbox: no untrusted code runs here (ENG-2), and the per-run sandbox the Python strategies needed is gone with them.

**The container** mounts `/app/data` read-write (its outputs live in the users' folders) and nothing else; it is on the internal network only, for Postgres. Its CPU and memory share is DEP-6's (the platform's decisions).

**Determinism.** The child pins every numeric library to one thread (`OMP_NUM_THREADS=1`, `OPENBLAS_NUM_THREADS=1`, `MKL_NUM_THREADS=1`) and takes its seed from `job.json`. The seed is derived from the scope, the view and the analysis's name: the first eight bytes of SHA-256 of `<run_id>/<adjustment_id|base>/<analysis name>` for a run, `<sweep_id>/base/<analysis name>` for a sweep or a walk-forward, read as an unsigned 64-bit integer (stored as `analyses.seed`, a `numeric(20,0)`, since it does not fit a signed `bigint`). So analysing the same view again gives the same report, byte for byte (the analytics plan §1, "Reproducible"); the seed is written into every item that uses it.

**The package:**

```
python/
  pyproject.toml  uv.lock
  ssp_worker/
    __main__.py        the supervisor: configuration, claiming, leases, the market-hours check (§5)
    child.py           the child: reads job.json and view/, runs the analyses, writes the outputs (§6)
    jobs.py            the jobs table: claim, renew, finish, requeue
    market_hours.py    the session in force and the holiday check, from Postgres
    inputs.py          reading view/, the S table and the ledger; refuses an unknown ssp_schema
    report.py          the item record, report.json and manifest.json
    analyses/          one module per analysis of §7, each a pure function of its inputs and its seed
    figures/           one module per figure family, each returning a Plotly figure
tests/python/          the tests of §8; fixtures in tests/fixtures/
```

**As built (B6, `fbcafb9` to `526140e`):**

- **The package:** `__main__.py` holds the configuration and the acceptance lines, and the loop is `supervisor.py`; `jobs.py`, `market_hours.py`, `inputs.py`, `report.py` and `child.py` are as listed; `series.py` gives a view's daily series as Rust's metrics take it (every day but the gaps, a removed day flat), and for the permutation test the kept days alone: a removed day told it nothing, so it counts in neither n nor the exact 2ⁿ test, and with fewer than 2 kept days the p-value is null with that reason, the one day's mean still known. `analyses/` holds `permutation.py` and `base.py` (an analysis's declared items, tables and figures), `figures/` holds `distribution.py`. The fixtures are in `tests/python/fixtures/results/`, written by `ssp-core` through the app integration test `worker_files.rs`, which fails when the committed bytes go stale.
- **`job.json`** holds `analysis_id`, `job_id`, `kind`, `scope` (for a run its `run_id` and its `view`, `base` or the adjustment's id), `folder`, `analyses` (every built one for kind `full`, else the kind), `parameters`, the `seed` as a decimal string, and `limits`. Each analysis draws from PCG64 seeded by the seed and the first four bytes of SHA-256 of its name.
- **`job.json`'s `ruin_level`** is the strategy's own level (ANA-8), a fraction of the capital above 0 and at most 1. Absent or null, ruin is equity reaching zero; a request cannot change it, and every result names the level it used. The supervisor reads it from the strategy version's `ruin_level` (absent, null, a number or `{"param"}`): a parameter takes a trial's own value from `runs.parameters`, else its declared `value`. A reference that resolves to nothing fails the job by name, never falling back to equity reaching zero, which would report a level the strategy did not set.
- **The limits** are set by the child itself once its libraries are loaded, from `job.json`'s `limits`; set before, RLIMIT_AS refuses pyarrow's and SciPy's shared objects as an `ImportError`. A `MemoryError` inside one analysis fails that analysis alone, named as `the analysis exceeded its memory limit, SSP_WORKER_MEMORY_MIB=<n>`, and the report is `partial` (D4); one outside the analyses, reading the inputs or writing the report, exits 3, and a refused input 4 with its reason on stderr's last line; the stderr goes to `tmp/<job>.stderr` and is logged when the child ends. Unset, the limits are 30 CPU seconds, 1,536 MiB of address space and 60 s of wall clock. B6 set 1,024 MiB from a child with one analysis; B7's libraries reserve more, and address space is reservation, not use: a child over 680 days peaks at 1,238 MiB of address space and 397 MB resident on `falcon`, and at 1,024 MiB it died in 1 of 6 runs over 68 days and 6 of 6 over 680. Most of that reservation was two allocators': pyarrow's mimalloc pool, about 1 GiB at its first allocation, and a 64 MiB arena of glibc's for each thread that allocates. Since D4 the supervisor gives the child `MALLOC_ARENA_MAX=1` and `ARROW_DEFAULT_MEMORY_POOL=system` beside the thread pins, and the child reads its inputs single-threaded, so running out is a `MemoryError` rather than a pyarrow thread that fails to start; a full analysis of an 84-day view peaks at 747.7 to 755.1 MiB of its 2,048 on `beonedge`, against 2,028.8 to 2,035.0 MiB before, when 1 run in 10 died ([the report](../../reports/2026-11-22/d4-address-space.md)).
- **The job row** is mirrored into the `analyses` row at every change (running, queued, done with its summary, failed with `{"error"}`), and `ssp-app`'s runner, which releases lapsed leases, mirrors a lapsed one too. Stopped, the worker queues its running jobs again as `worker_stopped`, counting no attempt. At start it logs a database past the newest migration it knows and works on, since after a rollback the previous release runs on what its successor migrated and a schema only adds (RULES.md rule 9), and seeds `max_analysis_jobs` from `SSP_MAX_ANALYSIS_JOBS` when absent.

**As built (B7, `b480029` on):**

- **What a kind runs** (builder's choice, `analyses.RUN_KINDS`, `SWEEP_KINDS` and `WALK_FORWARD_KINDS`): `validation` on a run is `permutation`, `sign_tests`, `bootstrap` and `montecarlo`, `monte_carlo` is `montecarlo` alone and `regimes` is `regimes_markov`, `regimes_hmm`, `conditional` and `breaks`; on a sweep `validation` is the full suite without `sweep_charts`, and on a walk-forward the full suite. A sweep has no `monte_carlo` or `regimes`, and the route refuses them.
- **What runs:** `job.json`'s `analyses`, for kind `full` every one of `analyses.FULL`: `permutation`, `sign_tests`, `bootstrap`, `montecarlo`, `distribution`, `dependence`, `stability`, `clustering`, `conditioning`, `conditional`, `regimes_markov`, `regimes_hmm`, `breaks`, `options`, `sizing` and `charts`. Beside `analyses/`, shared code sits in the package: `headline.py` (the headline metrics over any resample of the days, the one definition of a value and of its interval), `volatility.py` (the causal fits, HAR-RV and terciles), `regimes.py`, `bocpd.py`, `conditional.py`, and `comparison.py` and `snooping.py` for the sweep's analysis.
- **`job.json`'s `market`** is `{name, path}` of the underlying's table, the index read from the run's strategy version, or null for a stock or an index whose table is not written yet; an analysis that needs it is then null with `needs: "market table"`. A listed table that is missing refuses the job. `market_of` stops at the view's last day, so a table that grows later leaves an unchanged view's report byte-identical.
- **Causal fits:** every forecast and model label comes from parameters fitted on data before its window, refitted every 20 sessions from 60 returns. A label is the *predicted* probability, from the day before. A fit that did not converge, an EGARCH with a negative size effect (arch reports some as converged, with absurd forecasts) or a singular HMM leaves its window unknown and counted in the item's `failed`.
- **Builder's choices, each stated in its item:** 10,000 bootstrap replicates and Monte Carlo paths; BCa intervals, the percentile interval where bias correction has no value; a rolling window of 20 sessions; Ljung–Box over ⌈ln N⌉ lags; a volatility target of the mean forecast before the day, with no cap; BOCPD's expected run of 60 sessions and a prior from the first 20; a rank window of up to 252 sessions, at least 20; PELT's penalty of 2σ² ln N.
- **Not drawn in `full`:** the Greeks attribution stack and the smile, since a view holds no Greeks and no chain. A `smile` analysis, asked for by name, reads `view/smile.parquet` and `view/smile.json` from `<view>-smile/` (`smile_inputs.py`, `analyses/smile.py`), refuses other columns or keys, and solves nothing: its nine items are medians of the rows Rust wrote, and a stock's read `needs: "index chain"`. When the known rows fall short of the view's kept days, `params.reading` says why in words. `attribution`'s says how many kept days held a position, and `attribution.pct_slippage` is null with "the view sets no slippage percentage" when none is set.
- **The sign tests** (`analyses/sign_tests.py`, with no draws, so no seed): `sign_tests.wilcoxon` over the kept days and `sign_tests.win_rate` over the trades, each one-sided above, as the permutation test is, with flat days and flat trades dropped and counted in `zeros_dropped`. Builder's choices: the worker computes both, not Rust as the plan first had it, since `scipy` has them; the win rate is against an even chance, the reference's p0, and `reading` says that tests the median trade, not profit. Wilcoxon is exact up to 50 days with no ties, over every sign assignment up to 13 with ties, and the normal approximation otherwise, as `scipy`'s own `auto`, chosen here so that `exact` says what ran. Fewer than 2 kept days, or than 2 that are not flat, leaves it null, since `scipy` answers p = 1 for an all-flat series.
- **Rounding is not a spread:** values that agree within 10⁻¹² (relative or absolute) draw as one value, their median, through `figures.diagnostics.settled` at both `np.histogram` calls, exactly as values all equal do; the item, its `ci` included, is untouched. A run that loses every day gives the same Calmar in every resample but for a few ulps, as one trial winning every split does for CPCV's paths: below about 40 ulps numpy refused the bins, which failed the analysis, and above that it drew bars of noise. A paisa on ₹1 crore is 10⁻⁹, so nothing real sits this close.
- **A null says why:** every item whose value is null carries `params.reason`, or `needs`, or the `error` of an analysis that raised, and `report.explained` adds the reason only to a null. The reason names what is actually missing: a run that needs capital says only that, and two series with no day in common say they share none rather than that they match.
- **A sweep:** `job.json` adds `sweep`: its `kind`, its `objective`, its `trials_total`, a walk-forward's `embargo_sessions` (null for a sweep) and `trials`, each `{run_id, daily, view}`: `daily` from `trial_ledger.daily_path`, `view` the `view.json` beside it, which are the only trial files the child reads. `summary.parquet` and every series are checked and hashed; a trial with no listed series, or a series gone, refuses the job. Its `analyses` are `analyses.SWEEP_FULL`: `snooping`, `sharpe_difference`, `sweep_charts`, `pbo` and `cpcv_paths`. Every trial counts (VAL-1): a trial with an unknown day cannot enter the matrix, and a failed one never reaches the summary, so while any is left out the reality check, SPA, StepM and the confidence set are null, because a correction over survivors proves nothing. Every item carries `trials`, the sweep's full count, with `left_out`, `not_in_summary` and `days_not_shared`, the days only some trials have. A trial that never traded is an attempt, not a gap (VAL-5): its P&L is known to be zero, so it stays in N, every item counts it as `flat_trials`, SPA reads its studentised statistic as 0 and names it in `no_variation`, and a null `sharpe` or `sharpe_lo` scores 0, since its 0/0 is not unknown data. A null on any other objective stays unscored, and a trial with an unknown day is still left out. `sharpe_difference` compares the plan's daily excess returns, the one Sharpe used everywhere, on the days the two trials share, and with no capital names what it needs. The best is by the objective's direction over all the trials, from `metrics.json`'s value; a value that is not a number is not scored. While any trial has no score or is absent the best is unknown, and when either of the best two is left out nothing is compared, since the next pair is not the best two. StepM is arch's and non-studentised, and says so. The model confidence set uses the max statistic: the R statistic took 5 s at 100 trials and over 2 minutes at 300, the max 3.2 s at 1,000.
- **A comparison** (B7): `job.json` adds `compare`, the two runs' `{run_id, daily, view}` from each run's `analysis/base/view/`, and `analyses.COMPARE_KINDS` runs `compared_sharpe` (`analyses/pair.py`): one item, `compared_sharpe.difference`, the first run's daily Sharpe ratio less the second's by the same `comparison.compare` as the best two trials, over the days the runs share, with each run's `days_not_shared` in its params. A run with an unknown day, no capital, too few days or the same days leaves it null, naming why. Builder's choice: exactly two runs and their base views, since a test of more than two would need the multiple-testing correction the sweep's suite has, and the request carries one `adjustment_id`, not one per run; [http-api](../../../plans/next/http-api.md) §6.
- **A walk-forward** runs `analyses.WALK_FORWARD_FULL`, `walk_forward`, `pbo` and `cpcv_paths`, the first over `summary.parquet`'s `is_oos` and `window_index`: each trial's series covers only its own window, so these do not meet on shared days. Each window pairs its best in-sample trial, by the job's own order (the objective's direction, then the lower `trial_index`), with its one tested trial; a window without both, or with either's days all gaps, is incomplete: the net P&L, drawdown and efficiency are then null, naming it, and only the complete windows' rows and figures stay, with no stitched curve. A tested trial whose parameters are not the chosen trial's, an in-sample day of any of the window's trials on or after its first tested day, or windows that overlap out of sample refuse the job, naming the window: each would be leakage or an unrelated trial reported as the result. The stitched equity runs across the windows in date order, whatever their numbers. The efficiency is the mean daily net P&L out of sample over the same for the chosen trials, annualised alike, null when the in-sample mean is not above zero. Each `walk_forward.*` item names `embargo_sessions`, `purge` and `trades_dropped` in its params. `purge` says what a purge holds out (VAL-8): everything entered at or after the first spanning trade's decision, companion legs and later trades too, even those closed inside the in-sample, or that no position outlives a session; its words name the in-sample alone, because a walk-forward kept from before VAL-7 and analysed again purged nothing else. `trades_dropped` (VAL-7) is the tested trials' sum of the key in `metrics.json`, and the table has each window's count. It is null while a window is incomplete or a kept tested trial has no count, so a walk-forward from before the key reads unknown, never 0 (rule 9). A trade whose expiry passed unsettled inside a window is not dropped: its exit stays unknown, and so do the stitched figures (rule 5).
- **PBO's figures** (`analyses/pbo.py`, in both suites) draw what Rust stored, reading one scope's table at a time: `pbo_logit_histogram` and `pbo_scatter`, each ending `_<window>` for a walk-forward's window, from `view/cscv.parquet` or `view/cscv.<window>.parquet`. Each scope's item, `pbo.probability` (`.<window>` for a window), quotes Rust's figure and its threshold. Whether to draw rests on the `pbo` figure's `unknown` in `validation.json`, never on the file, which can exist and be empty: an unknown PBO draws nothing and its item gives the reason. A sweep with no `validation.json` is analysed all the same, and its item says so with `needs: "validation.json"`. A scope with `carries_positions` true (VAL-9) keeps its numbers and says so: the item's `params.reading` and each figure's subtitle read "unpurged: this strategy carries positions, and the daily series can drop whole sessions but never one trade", the subtitle on two lines under a top margin of 130, since one line clips at a phone's width and two meet the label over the plot. False, or a `validation.json` from before the key, says nothing either way (rule 9), and an unknown PBO has nothing to mark. A known PBO whose table is missing, of another `ssp_schema`, with other columns or without one row per `combinations` refuses the job. Builder's choices: the histogram's bins are numpy's `auto` rule, as the return histogram's, with a line at zero, where a combination counts as overfit; the scatter draws every combination as a `scattergl` trace of numpy arrays, which Plotly writes as typed arrays (`bdata`, exact float64), the worker's only figure stored so, and plotly.js 4.2.0 reads them. Written as JSON numbers, 20 windows at S = 20 were stopped at the 30 CPU seconds with 194.6 MiB written, and since `report.json` comes last that lost the whole report. **Measured on `falcon`,** the child running `pbo` alone at the default limits on synthetic tables, imports included: S = 16, 12,870 rows, 2.52 CPU seconds and 0.3 MiB of figures; 20 windows at S = 16, 2.67 s and 5.3 MiB; 20 windows at S = 20, 3.7 million rows, 3.82 s, at most 388 MiB resident and 75.3 MiB.
- **CPCV's figure** (`analyses/cpcv_paths.py`, in both suites) draws `cpcv_paths_histogram`, ending `_<window>` for a walk-forward's window, from `view/cpcv.parquet` or `view/cpcv.<window>.parquet`: every path's daily Sharpe ratio in numpy's `auto` bins, with a line at zero. Each scope's item, `cpcv_paths.median` (`.<window>` for a window), quotes Rust's median, its `spread` (null for one path) and `below_zero`. It follows PBO's rules, shared in `analyses/scoped.py`: `unknown` decides, never the file; a sweep with no `validation.json` says so; a known figure whose table is missing, of another `ssp_schema`, with other columns or without one row per `paths` refuses the job. A `validation.json` from before the figure is read all the same: PBO is drawn, and this item says so with `needs: "cpcv_paths"`. One path, or paths all equal, leaves numpy one bin a full unit wide around the value, so its bar can cross zero while `below_zero` says no path is below it.

**The states an analysis shows** are its job's ([data-model](../../../plans/next/data-model.md) `jobs`):

| State | Means | The dashboard shows |
| --- | --- | --- |
| `queued` | waiting for a worker, or for the close (§5) | its place in the queue, or "after today's close, 15:40" |
| `running` | a child is computing | the time so far |
| `done` | a report exists, `complete` or `partial` (§6) | the figures and tables; a partial report names what failed |
| `failed` | the child was killed or its outputs refused (§6) | the reason, and "analyse again" |
| `cancelled` | a user or the admin stopped it: `ssp-app` while it was queued, the supervisor once it was claimed | that it was stopped, and "analyse again" |

**Cancelling.** `ssp-app` sets `cancel_requested` on a claimed or running job and cancels a queued one itself. The supervisor reads the flag for its children at every tick, at least once a second ([data-model](../../../plans/next/data-model.md) §6, "cancellation reaches a running job within a second"): it terminates the child and ends the job `cancelled`, mirrored into the `analyses` row with the bytes the folder holds beside `view/`, as `user_storage` needs. A child that has already exited is settled as it ended, whatever was asked after. A cancel seen at the open ends the job instead of queueing it again, and one left on a job queued again ends it at the first tick after its claim. Its partial outputs stay until an "analyse again" clears them (§4, step 2); the job row, not the folder, says nothing finished.

**One run, end to end** (example A of [strategy-spec-examples.md](../../next/strategy-spec-examples.md), illustrative times):

1. The run over every archived NIFTY day finishes at 18:02. In the transaction that marks it done, `ssp-app` has written `runs/<run_id>/analysis/base/view/` and queued an `analysis` job.
2. The supervisor claims it (the market is closed), clears the folder of anything but `view/`, writes `job.json` and starts the child.
3. The child reads the view and `market/daily/NIFTY.parquet`, computes §7's run analyses, and writes `report.json`, `tables/`, `figures/` and `manifest.json`.
4. The supervisor checks the outputs, records the summary and marks the job `done`; the result page draws the figures.
5. At 10:05 the next morning the user sets "VIX above 15 at entry" and 0.5% slippage on the result. `ssp-app` recomputes the metrics at once and shows them, records the adjustment as a trial, writes `analysis/<adjustment_id>/view/` and queues a job. The market is open, so the job waits, and runs after the 15:40 close.

## 5. Not while the market is open, when the admin's hold is on (PRJ-6)

**Since D8 (2026-11-23) the hold is the admin's setting `market_hours_hold`, off unless set:** off, the supervisor claims and runs analyses through the session and stops none at the open; it reads the setting at each claim and tick (`market_hours.held`), so a change needs no restart. With it on, **the supervisor claims no job during the F&O session in force** on a trading day: each exchange's open and close from `market_sessions` for that date, held while either is open, a weekday counting as a trading day for an exchange unless `exchange_holidays` lists it for that exchange ([architecture](../../../plans/next/architecture.md) §3, the platform's PRJ-8). Both tables are read from Postgres at each claim, so a changed session (15:40 from 2026-08-03; to 15:45 from 2026-12-07, the [costs reference](../../../plans/reference/indian-market-costs-and-contracts.md)) needs no release.

**At the open,** a running child is terminated, its partial outputs are left to be removed by the next attempt (§4, step 2), and the job goes back to `queued` with the reason `requeued_at_open`. It starts again from the beginning after the close: an analysis is minutes at most (§7), so it keeps no partial state. A job queued during the session waits, and the dashboard says when it will start ("analysis after today's close, 15:40").

**What stays available meanwhile** is `ssp-app`'s: reading finished results, and applying an adjustment, whose Rust metrics are recomputed at once; only its analysis waits for the close.

## 6. Outputs and failures

**The outputs**, in the analysis folder beside `view/`:

| Path | Holds |
| --- | --- |
| `report.json` | every number, as `{ "value", "n", "ci": [lo, hi] \| null, "method", "params", "seed" \| null, "unit" }` (ANA-2), grouped by the analytics plan's sections, and `status`: `complete` or `partial` |
| `tables/<name>.parquet` | each analysis's tables (a regime's conditional metrics, the bootstrap distribution's quantiles, the SPA's p-values per trial) |
| `figures/<name>.json` | **Plotly figure specifications** the dashboard draws (ANA-3), each validated against Plotly's schema before it is written |
| `manifest.json` | the reproducibility record: the inputs and their hashes, the seeds, the versions of `ssp_worker` and of every library, the wall time of each analysis |

An illustrative `report.json` (the numbers are not from the archive):

```json
{
  "status": "partial",
  "scope": { "run_id": "run_01JB…", "view": "base", "days_kept": 61, "days_removed": { "dte": 7 } },
  "items": {
    "bootstrap.sharpe": { "value": 1.84, "n": 61, "ci": [0.21, 3.40], "method": "stationary bootstrap, Politis–White block length",
                          "params": { "block": 4.2, "reps": 10000 }, "seed": 1234567890123, "unit": "annualised, π = 0.92" },
    "regimes.hmm":      { "value": null, "error": "ConvergenceError: no fit within 500 iterations" }
  }
}
```

**As built (B6):** `report.json` also carries `ssp_schema`, the `scope` with `days_kept`, `days_removed` and `days_gap`, the `tables` and `figures` written, the `failed` analyses and the `missing` tables and figures they declared; an item's `seed` is a decimal string, null when no draw was random. `manifest.json` holds `analysis_id`, the SHA-256 of each input read, the seed, the versions of Python and of every installed distribution, and each analysis's wall seconds. A figure is Plotly's JSON with `ssp_schema` beside `data` and `layout`, template `none`, plain lists. JSON is written with sorted keys and no NaN, Parquet with zstd and `ssp_schema` in its key-value metadata. The job's summary, in its progress and the `analyses` row, is `{status, failed, tables, figures}`.

**One analysis failing does not fail the report.** Each analysis runs in its own `try`: an exception makes its items `{"value": null, "error": "<exception type>: <message>"}`, its figures absent and listed as missing, and the report `partial`. The traceback goes to the job's log, capped; the dashboard shows which analyses failed and why.

**The job fails** when the child is killed by a limit (the limit is named), exits non-zero, or leaves an output the supervisor's check refuses (`report.json` that does not parse, a figure listed but absent, a figure that fails Plotly's validation); or when an input is missing or of an `ssp_schema` the worker does not know (the path and the version are named). A failed analysis never touches the run's own results, which stay valid and visible.

## 7. What it computes, and how fast

The W items of [analytics-plan.md](../../next/analytics-plan.md), by scope:

| Scope | Analyses (the analytics plan's sections) |
| --- | --- |
| a run's view | the permutation test, the Wilcoxon signed-rank test and the binomial test of the win rate (§5); stationary or circular block bootstrap intervals for every headline metric and the Monte Carlo fan chart of drawdown, losing streak, final P&L and ruin (§5); distribution, serial dependence, stability, volatility clustering, volatility conditioning, regime models with filtered probabilities and the conditional metrics (§6); realised against implied volatility and IV rank (§7); the Kelly growth curve and the risk of ruin by fraction (§8); every figure of §9 that one run has |
| a view, when asked | each day's P&L attribution and the book's Greeks, and the smile's three measures at each day's open, first entry and close (§7), from what `market_read` wrote (§2) |
| a sweep or a walk-forward | White's reality check, Hansen's SPA, Romano–Wolf's StepM and the model confidence set over the trials, the Ledoit–Wolf test between the best two (§5); the sweep heatmap and stability view, the walk-forward's stitched equity and parameter path, PBO's logit histogram and the in-sample against out-of-sample scatter (§9), drawn from the R-sweep numbers Rust stored |

**Budgets**, `-unverified` until measured on `beonedge` (rule 19), from the analytics plan §10: a run's analysis over 70 days in under 30 seconds on one core; the validation suite on a 1,000-trial sweep over 70 days in under two minutes on the worker's 1.5 cores; a 10,000-path Monte Carlo of a 500-trade run in under five seconds. The wall-clock limit is set from these once measured. **Measured on `falcon`** with every run analysis, one thread, at the default limits, the machine loaded by other builds, four runs each: over 68 days 3 to 12 s of wall clock, 5 to 9.5 CPU seconds, 1,209 MiB of address space and about 300 MB resident; over 680 days 7.5 to 12 s, 9 to 14.4 CPU seconds, 1,237 MiB and 375 MB; the Monte Carlo 0.53 s. A sweep of 1,000 trials over 70 days, three runs: 5.5 to 10.7 s of wall clock, 7 to 8.2 CPU seconds, 1,249 MiB and 395 MB.

**Libraries,** pinned in a `uv` lock file and listed in the build log, nothing installed at run time: numpy, scipy, polars, pyarrow, statsmodels, arch, hmmlearn, ruptures and plotly (the analytics plan §11; `ruptures` joined the lock with B7). quantstats and empyrical are not used for fixed-lot runs, since they compound returns. What no maintained library implements on the Python side, the Ledoit–Wolf Sharpe-difference test and BOCPD, is written in `python/ssp_worker/` (`comparison.py`, `bocpd.py`). Neither paper's data is in hand, so each is tested otherwise: BOCPD against the posterior enumerated over every segmentation, Ledoit–Wolf against finite differences, the Jobson–Korkie form with Memmel's correction, and an AR(1)'s long-run variance. Hansen's SPA is written directly too (`snooping.py`): arch 8.0's `studentize` flag never reaches its p-values.

## 8. The tests that must exist

Written first, in `tests/python/`, each watched failing with its fix undone (RULES.md rule 12):

- **Every statistic against a reference:** on the fixed series in `tests/fixtures/`, each analysis matches an independent implementation or the paper's worked example within a stated tolerance; the worker's headline metrics agree with Rust's `metrics.json` on the same view.
- **Triggers:** a finished fixture `builder_run`, `sweep` and `walk_forward` each queue one `analysis` job with the right scope and folder; applying an adjustment queues one; applying the same settings again queues none; a user's request on a finished run queues one and replaces the earlier outputs.
- **The view is the only input:** the child, run under an audit hook in the test, opens nothing outside its folder, the market table and the ledger paths `job.json` lists.
- **Cancelling:** one tick stops a running child and ends its job and analysis `cancelled` with the folder's bytes; only the job asked stops; a cancel at the open is not queued again; a child already exited is settled as it ended; the place freed goes to the next job.
- **Market hours:** with `market_sessions` and `exchange_holidays` seeded and the clock faked, nothing is claimed inside the session, a holiday listed for both exchanges is not blocked, one listed for one exchange alone still is (the platform's PRJ-8), and a job running at the open is stopped, requeued with `requeued_at_open`, and completes after the close with no leftover output.
- **Limits:** a child past its wall-clock limit, or past its memory limit outside the analyses, fails the job with that limit named; the supervisor stays up and claims the next job. An analysis past its memory limit is named in a `partial` report while those around it are written (D4), and a full analysis under the supervisor's environment peaks under half a 2,048 MiB limit.
- **Partial reports:** an analysis that raises leaves the others' items and figures intact and the report `partial`.
- **The hand-off** (`test_market_hand_off.py`): a market read's `view/` goes once its job is `done`, a full analysis keeps its own, and a read stopped at the open keeps it for its next attempt.
- **Determinism:** the same view and seed give byte-identical `report.json`, tables and figures.
- **Figures:** every figure validates against Plotly's schema, and the dashboard's fixture renders each one.
- **Look-ahead:** a regime label or a forecast for day *d* is unchanged when every day after *d* is deleted from the view and the market table (the analytics plan §12).

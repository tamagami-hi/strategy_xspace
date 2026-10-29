# The data model: a plan

**Status: decided 2026-10-29 (STK-5, PRJ-6, ACC-5, the engine's SPEC-3, SIM-3, SIM-4, SIM-5, ENG-8, ANA-6, ANA-7 and VAL-1); the tables, columns and file layouts below are the planning agent's build choices. Open: rows 23 (the slippage reference) and 26 (whether the slippage percentage covers exits), each stored so that its answer needs no migration. Nothing is built.** Names follow [architecture.md](architecture.md); the routes that read these are in [http-api.md](http-api.md).

## 1. Postgres or files

| Lives in | What | Why |
| --- | --- | --- |
| **Postgres** (`ssp-postgres`) | accounts, sessions, audit, shares, strategies and their versions, runs, adjustments, jobs, sweeps, the trial ledger, analyses' metadata, lot sizes, charges, sessions and holidays, the risk-free rate, settings | small, relational, transactional; queried by owner and status; the job queue needs row locks; dumped before every deploy |
| **Parquet files** under `/app/data` | fills, trades, daily P&L, equity curves, events, adjusted daily series, trial return series, the per-day market table, analysis tables | large, columnar, append-once, read by Rust (`parquet`/`arrow` crates) and Python (pyarrow, polars) without a copy through the database |
| **JSON files** under `/app/data` | per-run and per-adjustment `metrics.json`, analysis figures (Plotly specs) and reports | read whole by the dashboard; a summary of each is copied into its Postgres row for listing and sorting |
| **The registry** under `/app/data/registry/` | security ids | durable, append-only, shared ([security-id-plan](../../market_data/next/security-id-plan.md) §3) |

**Money is integer paise everywhere it is stored** (SIM-5): `bigint` in Postgres, `i64` in Parquet. **Times are `i64` Unix milliseconds** (as tickvault records them) **plus an IST `date`** wherever a row belongs to a trading day, so a query never converts time zones to group by day.

## 2. The Postgres schema

Sketches, not final DDL. `id` columns are `uuid` (v7, time-ordered) unless stated; `created_at`/`updated_at` are `timestamptz`; `owner_id` is `uuid references users(id)`. Every user-owned table has an index on `(owner_id, created_at desc)`.

### Accounts and sharing

```
users            id, username text unique (lower-cased), email text unique (lower-cased, the bound Google email),
                 role text check (role in ('admin','user')), password_hash text, must_change_password bool,
                 active bool, storage_quota_bytes bigint null, created_at, updated_at, last_login_at
sessions         id_hash bytea primary key (SHA-256 of the cookie value), user_id, csrf_token_hash bytea,
                 access_email text, created_at, last_seen_at, expires_at, revoked_at null, user_agent text, address inet
                 index (user_id) where revoked_at is null
login_attempts   id bigserial, username text, address inet, success bool, at timestamptz
                 index (username, at), index (address, at)
audit_events     id bigserial, at, actor_id null, actor_username text, action text, target_kind text, target_id text,
                 access_email text, address inet, detail jsonb      -- never a secret (accounts-and-access §5)
shares           id, run_id references runs(id) on delete cascade, owner_id, grantee_id references users(id),
                 created_at, unique (run_id, grantee_id)            -- ACC-5: a result shared read-only
                 index (grantee_id, created_at desc)
```

A strategy is never shared in place: a copy given to a user is a new strategy of theirs (below), so `shares` holds results only.

### Strategies

```
strategies          id, owner_id, name text, description text, latest_version int, archived bool,
                    copied_from_strategy_id uuid null, copied_from_version int null,   -- ACC-5: a copy given by another user
                    created_at, updated_at
                    unique (owner_id, name)
strategy_versions   strategy_id, version int, owner_id, created_at, created_by,
                    spec jsonb not null,      -- the document of strategy-spec.md, validated before insert
                    schema_version int,
                    primary key (strategy_id, version)
                    -- immutable (SPEC-3): no UPDATE is ever issued; a trigger refuses one
```

Every strategy is a builder document (ENG-2): there is no code strategy and no source file. **A copy** (`POST /strategies/{id}/copy`) inserts a strategy owned by the receiver whose version 1 is the source version's `spec`, with `copied_from_*` naming it; a name already taken by the receiver gets " (copy)", then " (copy 2)", and so on. The copy has its own trial count from zero, since its family is the receiver's (VAL-1).

### Runs, adjustments and jobs

```
runs        id, owner_id, strategy_id, strategy_version int, name text,
            date_from date, date_to date,
            data_mode text check (data_mode in ('second','ohlc','hybrid')), timeframe text null,
            fill_model text,                          -- SIM-1
            capital_paise bigint null,                -- ANA-7: entered per run, null = P&L-only metrics
            risk_free_ppb bigint null,                -- annual rate for the Sharpe ratio; null = "Sharpe of P&L"
            rate_table_as_of timestamptz null,        -- ENG-8: the risk_free_rates as read; null when no Greek was needed
            holdout_spent bool default false,         -- VAL-3: this run spent its family's hold-out
            cost_table_as_of timestamptz, cost_rows_unverified bool,       -- SIM-4: which admin rows were used
            status text check (status in ('queued','running','done','failed','cancelled')),
            sweep_id null, trial_index int null, parameters jsonb null,     -- set when the run is a trial
            current_adjustment_id uuid null,          -- the adjustment the dashboard shows by default; null = the base view
            metrics jsonb null,                       -- the summary of the base view's metrics.json for lists
            days_total int, days_done int, error text null,
            created_at, started_at, finished_at, results_bytes bigint
            index (owner_id, status), index (sweep_id)
run_adjustments
            id, run_id references runs(id) on delete cascade, owner_id, created_by, created_at,
            settings jsonb,                           -- below; canonicalised (keys sorted, lists sorted) before storing
            settings_hash bytea,                      -- SHA-256 of the canonical settings; unique (run_id, settings_hash)
            trial_id uuid references trial_ledger(id),
            metrics jsonb,                            -- the summary of its metrics.json
            analysis_id uuid null                     -- the analysis queued for it (PY-2)
            -- immutable: a new setting is a new row; applying an existing setting again makes that row current
jobs        id, owner_id, kind text check (kind in ('builder_run','sweep','walk_forward',
                                            'analysis','transcode','registry_check')),
            target_id uuid,                       -- the run, sweep, adjustment, analysis or day it works on
            status text check (status in ('queued','claimed','running','done','failed','cancelled')),
            priority int default 0, claimed_by text null, lease_until timestamptz null,
            attempts int default 0, max_attempts int default 3,
            requeues int default 0,               -- times it was stopped at the market's open (PRJ-6); not attempts
            progress jsonb,                       -- {"days_done":12,"days_total":60,"pnl_paise":…}, written ≤ 1/s
            cancel_requested bool default false, error text null,
            created_at, started_at, finished_at
            index (status, kind, priority desc, created_at)   -- the claim query
            index (owner_id, status)
```

**Views.** A run's results are always read through a view (the engine's ANA-6; [simulator](../../engine/next/simulator.md) §10). **The base view** is the strategy version's own `filters` and `slippage.pct_of_premium` ([strategy-spec](../../engine/next/strategy-spec.md) §3): the run row stores neither, since the version it names holds them. **An adjustment** is a later setting the owner applies, a `run_adjustments` row whose `settings` have the shape of the spec's `filters` plus the slippage keys, any key `null` (no filter; the percentage unset):

```json
{ "slippage_pct_ppb": 5000000, "slippage_scope": "every_fill",
  "vix": { "op": "above", "value_x100": 1500, "at": "entry" },
  "dte": [0, 1, 2], "weekdays": ["mon", "tue", "wed", "thu", "fri"],
  "excluded_dates": ["2026-08-15"], "regimes": { "vix_bucket": ["low", "mid"] } }
```

`slippage_pct_ppb` is the percentage of the premium in parts per billion (0.5% is `5000000`); `slippage_scope` is `every_fill`, `entry_only` or `exit_only` (SIM-3: a new run starts with `every_fill`, and the dashboard offers all three). `vix.op` `above` keeps a day whose VIX is greater than the value and `below` one whose VIX is lower; `vix.at` is `entry` (the day's first entry second) or `day_open`; a day exactly at the value, or with VIX unknown at that second, is not kept (rule 5). For a BTST or positional strategy the day keys are refused (`validation_failed`): its filters ran inside the test and only the slippage keys apply.

**The claim.** A runner claims with `SELECT … WHERE status='queued' AND kind = ANY($kinds) ORDER BY priority DESC, created_at FOR UPDATE SKIP LOCKED LIMIT 1`, then sets `claimed`, `claimed_by`, `lease_until = now() + 60 s` and renews the lease every 20 s. A job whose lease lapsed is reclaimable (attempts + 1); after `max_attempts` it fails. The per-user and global limits of §4 are checked in the same transaction. `NOTIFY ssp_jobs` wakes the claimers on insert. **The claim query is not run while the market is open** (PRJ-6, [architecture](architecture.md) §3), and at the open each runner returns its running jobs to `queued` (`requeues + 1`, reason `requeued_at_open`, no attempt counted), after removing their partial output; a sweep's or walk-forward's finished trials keep their rows and are skipped when it resumes.

### Sweeps, the trial ledger and analyses

```
sweeps        id, owner_id, strategy_id, strategy_version int, kind text check (kind in ('grid','random','walk_forward')),
              grid jsonb,                            -- parameter names to value lists or ranges
              split jsonb null,                      -- walk-forward: in/out-of-sample windows, anchored or rolling
              objective text, trials_total int, trials_done int, status text, created_at, finished_at
trial_ledger  id, owner_id, strategy_id,             -- the family (analytics-plan §4)
              source text check (source in ('run','sweep_trial','adjustment')),
              run_id uuid null, sweep_id uuid null, trial_index int null, adjustment_id uuid null,
              daily_path text,                       -- the trial's daily P&L series
              created_at
              index (strategy_id, created_at)
              -- one row per trial of a family, whatever made it (VAL-1); never deleted while the strategy exists
trials        sweep_id, trial_index int, trial_id uuid references trial_ledger(id), run_id uuid,
              parameters jsonb, is_oos bool, window int null,
              daily_path text,                       -- sweeps/<sweep_id>/trials/<trial_index>/daily.parquet
              summary jsonb, primary key (sweep_id, trial_index)
              -- every trial is kept, including failed ones; a failed trial keeps its error
strategy_trial_counts
              strategy_id, owner_id, trials_total bigint, updated_at
              -- the count of trial_ledger per strategy, kept for speed: the N that the deflated Sharpe ratio needs
analyses      id, owner_id, subject_kind text check (subject_kind in ('run','sweep','compare')), subject_ids uuid[],
              adjustment_id uuid null,               -- the adjustment of a run it analyses; null = the base view
              kind text,                             -- 'full' after every run (PY-2); 'validation', 'monte_carlo', 'regimes' on request
              automatic bool,                        -- queued by a run, sweep, walk-forward or adjustment, not by a user
              parameters jsonb, seed bigint,         -- every random procedure records its seed (VAL-1)
              status text, output_path text, summary jsonb, created_at, finished_at
```

**What counts as a trial:** a finished run (its base view's daily series), each sweep and walk-forward trial, and each adjustment whose settings are new for its run (its view's daily series): choosing a VIX threshold after seeing the results is a search like a sweep (ANA-6). Applying settings a run already has records nothing new.

### Admin tables (SIM-4, ENG-8, PRJ-6)

The four simulator tables are the simulator's ([simulator](../../engine/next/simulator.md) §2 and §6, which own their semantics); every row carries `source`, `verified bool default false`, `verified_by uuid null`, `verified_at null` and `note`, and is seeded from [the costs reference](../reference/indian-market-costs-and-contracts.md) unverified (SIM-4).

```
market_sessions  id bigserial, exchange text ('NSE','BSE'), segment text ('fo','cm'),
                 open time, close time, expiring_index_close time null, effective_from date
                 unique (exchange, segment, effective_from)
lot_sizes        id bigserial, underlying text, instrument_kind text
                   check (instrument_kind in ('index_option','index_future','stock_option','stock_future','equity')),
                 lot_size int, first_expiry date        -- applies to contracts expiring on or after it (a lot is the contract's, not the day's)
                 unique (underlying, instrument_kind, first_expiry)
charge_rates     id bigserial, exchange text ('NSE','BSE'),
                 instrument_kind text check (… in ('index_option','index_future','stock_option','stock_future',
                                                    'equity_intraday','equity_delivery')),
                 component text check (component in ('stt','stt_on_exercise','exchange_txn','sebi_fee',
                                                      'stamp_duty','ipft','clearing','gst')),
                 side text check (side in ('buy','sell','both')),
                 basis text check (basis in ('premium_turnover','turnover','settlement_value','charges')),
                 rate_ppb bigint, applies_to text[] null, effective_from date
                 unique (exchange, instrument_kind, component, side, effective_from)
brokerage_plans  id bigserial, name text, instrument_kind text, per_order_paise bigint null, pct_ppb bigint null,
                 cap_paise bigint null, effective_from date
risk_free_rates  id bigserial, effective_from date unique,
                 rate_ppb bigint,                        -- the RBI repo rate, annual: 5.50% is 55000000 (ENG-8)
                 entered_by uuid, entered_at timestamptz, note text
exchange_holidays
                 id bigserial, date date, exchange text ('NSE','BSE'), description text,
                 source text, entered_by uuid, entered_at timestamptz
                 unique (date, exchange)
settings         key text primary key, value jsonb, updated_by uuid, updated_at
                 -- 'cache_budget_gib', 'max_jobs_per_user', 'max_builder_jobs', 'max_analysis_jobs',
                 -- 'max_replays_per_user', 'nightly_transcode_at', 'default_user_quota_bytes'
```

Rates are integers in **parts per billion** (`rate_ppb`): 0.1% is `1000000`, and NSE's IPFT of ₹0.01 a crore is `1`, which parts per million could not hold; no float touches a charge. A rate, session or brokerage row applies from its `effective_from` until the next row of the same key: a charge by the fill's IST date, a session by the trading date, a lot size by the **contract's expiry**, a risk-free rate by the trading date. Brokerage is a plan a run chooses, or none, which shows brokerage as unset (rule 7).

**`risk_free_rates`** starts empty and is never seeded or fetched (ENG-8, rule 7): the admin enters the repo rate in force from the archive's first day, and every change after. A day with no row in force has no IV and no Greeks. A row's rate is changed only by a new row or by a correction the audit log records; a run records `rate_table_as_of`, so a run made before a correction is known to have used the old value. **The reminder:** when the newest row's `entered_at` is more than 7 days old, the admin's `auth/me` carries a `risk_free_rate_stale` reminder and the dashboard shows it on every page ([dashboard](dashboard.md) §11). Entering the same rate again is how the admin confirms it is still current. **`ssp-feed` reads this table and `market_sessions`** for the IV and Greeks of its chains, through the role `ssp_feed`, which has `SELECT` on those two tables and nothing else ([architecture](architecture.md) §7); it reloads them every minute, so a rate entered on the admin page reaches the feed within a minute.

**`exchange_holidays`** starts empty and is entered by the admin. The market-hours hold (PRJ-6) treats every weekday as a trading day unless an `NSE` row lists it, so an empty table holds work on every weekday's session, the conservative reading. Past days come from the data (the calendar), never from this table.

### Migrations

Numbered SQL files in `migrations/` (`0001_accounts.sql`, `0002_strategies.sql`, …), embedded in `ssp-app` and applied at start under an advisory lock; `ssp-worker` only checks that the schema version is one it knows and refuses to start otherwise. **Every migration is readable by the previous release** (RULES.md rule 9): add a column in one release, start using it in the same one, drop the old one a release later; never rename in place. The deploy dumps the database first ([architecture](architecture.md) §7).

## 3. Files under `/app/data`

```
/app/data/
  registry/                                   the security-id registry (security-id-plan §3)
  market/daily/<UNDERLYING>.parquet           the per-day market table, written by transcode (below)
  users/<user_id>/
    runs/<run_id>/
      fills.parquet  trades.parquet  daily.parquet  equity.parquet  events.parquet   as executed
      metrics.json                            the base view's metrics (analytics-plan §2)
      run.json                                the run's full configuration, the cost and rate rows used, the code's hash
      analysis/<adjustment_id|base>/          one per view: the base view, then each adjustment (PY-2)
        view/                                 written by Rust before the analysis is queued
          view.json  daily.parquet  trades.parquet
        report.json                           the analysis's numbers, each with its sample size and interval (ANA-2)
        tables/<name>.parquet
        figures/<name>.json                   Plotly figure specifications (the engine's ANA-3)
        manifest.json                         inputs and their hashes, seeds, library versions, wall times
    sweeps/<sweep_id>/                        a sweep or a walk-forward
      trials/<trial_index>/daily.parquet      every trial's daily P&L series (VAL-1)
      summary.parquet                         one row per trial: parameters and headline metrics
      analysis/base/                          its analysis, laid out as a run's (view/ holds summary.parquet)
    analyses/<analysis_id>/                   an analysis a user asked for (a comparison, other parameters), laid out as a run's
    trials/<trial_id>.parquet                 the series of a trial whose run or sweep was deleted (§3, retention)
  tmp/                                        a job's scratch, removed when it ends
```

A run's directory is written under `runs/.<run_id>.partial/` and renamed when complete, so a crash never leaves a half run that looks finished; a view is written the same way. **Whether an analysis has finished is its `jobs` row**, never the folder: the dashboard shows an analysis only when its job is `done` ([analytics-worker](../../engine/next/analytics-worker.md) §4). The worker mounts `/app/data` and nothing else.

### Parquet schemas

All files carry a key-value metadata entry `ssp_schema` (an integer) so a reader refuses a version it does not know. `ts` is `i64` Unix ms; `date` is the IST trading date (`date32`); money is `i64` paise; `security_id` is `u32` (SID-2).

**`fills.parquet`**, one row per fill, **without the percentage slippage** (SIM-3), which an adjustment computes from `fill_price` and `quantity`:

| column | type | meaning |
| --- | --- | --- |
| `fill_id` | u32 | sequence within the run |
| `ts`, `date` | i64, date32 | the second the fill happened (*t + 1*, SIM-1) |
| `decision_ts` | i64 | the second the order was decided (*t*) |
| `security_id`, `leg` | u32, u16 | what was traded; the builder leg |
| `side` | i8 | +1 buy, −1 sell |
| `opens` | bool | true when the fill opens a position, false when it closes one (the `entry_only` and `exit_only` scopes read it, SIM-3) |
| `quantity` | i64 | units (lots × lot size) |
| `lots`, `lot_size` | i32, i32 | as the admin table gave them, with `lot_size_verified` (bool) |
| `fill_price` | i64 | paise, from the fill model |
| `decision_ltp`, `decision_bid`, `decision_ask` | i64 | the decision second's prices, all three kept; SIM-2's slippage is against the LTP |
| `spread_slippage` | i64 | paise, (fill − reference) × quantity against the trader (SIM-2) |
| `charges` | i64 | paise, the sum of the components below, at `fill_price` |
| `stt`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `gst`, `brokerage` | i64 | paise each |
| `reason` | dictionary string | `entry`, `stop_loss`, `target`, `trail`, `time_exit`, `overall_sl`, `re_entry`, `expiry`, `signal`, … |

**`trades.parquet`**, one row per round trip (entry to exit of one leg instance): `trade_id u32`, `leg u16`, `security_id u32`, `underlying` string, `option_type` (CE/PE/null), `strike` i64 null, `expiry` date32 null, `dte` i16 (calendar days from entry date to expiry; trading-day DTE in `dte_trading` i16), `entry_ts`, `exit_ts`, `entry_date`, `weekday` i8, `side`, `quantity`, `entry_price`, `exit_price`, `gross_pnl`, `spread_slippage`, `charges`, `net_pnl` (all i64 paise, as executed), `mae`, `mfe` (i64 paise, worst and best open P&L during the trade), `holding_seconds` i32, `exit_reason`, `re_entry_count` i16, `entry_fill_id`, `exit_fill_id` (u32). Under a view the trade list is recomputed from its fills, with a `pct_slippage` column and `charges` and `net_pnl` at the adjusted prices.

**`daily.parquet`**, one row per day that the run covered, including days with no trade: `date`, `status` (`traded`, `no_trade`, `no_data`, and `filtered` only for a BTST or positional strategy's in-run filters), `trades` i32, `gross_pnl`, `spread_slippage`, `charges`, `net_pnl` (before any view), `max_open_profit`, `max_open_loss` (the day's best and worst mark-to-market, i64 paise), `max_profit_ts`, `max_loss_ts`, `dte_nearest` i16, `weekday` (`mon`…`fri`), `first_entry_ts` i64 null, `vix_open`, `vix_entry`, `vix_close` (i64 ×100; `vix_entry` is VIX at the day's first entry second, null with no entry or when unknown), `regime_labels` (map from label kind to the label at the entry second, causal only, ANA-5), `spot_open`, `spot_close` (paise), `gaps` i32 (seconds missing inside the strategy's window), `data_source` (`store`/`archive`/`candles`). These are the values a view filters on, so nothing it needs requires the test again.

**A view's `view/daily.parquet` and `view/trades.parquet`** are [analytics-worker](../../engine/next/analytics-worker.md) §3's: one row per session day of the run's range, kept or not, with `kept`, the reason a day was removed and the daily columns with the slippage percentage applied (a kept day without a trade has zero P&L, a flat day as ANA-4 counts it); and the kept days' trades with the percentage applied and their charges recomputed. The view's `daily.parquet` is also its trial's series in the ledger.

**`equity.parquet`**, the mark-to-market curve as executed. Per second for 60 days would be ~1.4 million rows per run, so it is **downsampled: one row per minute (the minute's last second), plus every second on which a fill happened, plus each day's first and last second.** Columns: `ts`, `date`, `realised`, `unrealised`, `equity` (i64 paise, cumulative from the run's start), `open_positions` i16. Under a view the curve is recomputed on request from it and the view's fills (a removed day contributes nothing). The full per-second curve of one day is computed again on demand from the replay (the replay viewer), never stored.

**`events.parquet`**, the decision log: `ts`, `date`, `kind` (`condition_true`, `order`, `skip_filter`, `re_entry_armed`, `gap`, `warning`, …), `leg` u16 null, `security_id` u32 null, `detail` (JSON string). It is what the trade list's "why" column reads, and it is capped (`SSP_MAX_EVENTS_PER_RUN`, a target of 1 million rows) with a final `events_truncated` event when cut.

**Trial `daily.parquet`**: `date`, `net_pnl`, `gross_pnl`, `trades` only, so a sweep of 1,000 trials over 60 days is 60,000 small rows, enough for the deflated Sharpe ratio and the probability of backtest overfitting ([analytics-plan](../../engine/next/analytics-plan.md)).

**The per-day market table** (`market/daily/<UNDERLYING>.parquet`, the analytics plan's S table), one row per archived trading day of an index, written by `transcode` and read by the analyses so the worker never opens the archive. Its columns are [analytics-plan](../../engine/next/analytics-plan.md) §1's, which owns them: `date`, `spot_open`, `spot_close`, `vix_open`, `vix_close`, `realised_vol` (the day's unannualised realised variance of 1-second log returns), `atm_iv_open`, `atm_iv_close` (null when unknown). The ATM IVs use the risk-free rate in force (ENG-8), so a day whose rate row is added or corrected is written again.

### Retention and quotas

- A user's storage is the sum of their `runs.results_bytes` (views and analyses included), sweeps and analyses, kept in Postgres as files are written. **A quota** (`users.storage_quota_bytes`, else the `default_user_quota_bytes` setting, which the admin sets; no default is invented, so with none set there is no quota) refuses new jobs when exceeded, with a message naming the usage.
- **Nothing is deleted automatically.** A user deletes their own runs, sweeps and analyses (the database rows and the directory together, in that order of a transaction then a rename to `.deleted/` and removal); a run that a sweep or an analysis cites can only be deleted with it. Deleting a run removes its shares and adjustments with it; a copy of a strategy is independent of its source and survives it.
- **Trials are never deleted on their own** while their strategy exists (VAL-1): deleting a run, a sweep or an adjustment keeps its `trial_ledger` row (its series is kept under `users/<user_id>/trials/<trial_id>.parquet`), so the next deflated Sharpe ratio still counts it.

## 4. Configuration and limits

| Setting (env at first start → `settings` row after) | Meaning | Value |
| --- | --- | --- |
| `SSP_MAX_JOBS_PER_USER` → `max_jobs_per_user` | running jobs per user; the rest queue | 1 ([architecture](architecture.md) §6) |
| `SSP_MAX_BUILDER_JOBS` → `max_builder_jobs` | builder runs at once, all users | 2 |
| `SSP_MAX_ANALYSIS_JOBS` → `max_analysis_jobs` | analysis jobs at once, all users | 2 |
| `SSP_MAX_REPLAYS_PER_USER` → `max_replays_per_user` | live replay sessions per user | 1 |
| `SSP_CACHE_BUDGET_GIB` → `cache_budget_gib` | the replay store's budget (CACHE-3) | none: unset means the store is unconfigured and days replay from the archive |
| `SSP_SESSION_DAYS` | app session length (ACC-1) | 7 |
| `SSP_WORKER_CPU_SECONDS`, `SSP_WORKER_MEMORY_MIB`, `SSP_WORKER_WALL_SECONDS` | each analysis job's limits (PY-2) | targets set by the build after measuring; no value is invented here |
| `SSP_MAX_EVENTS_PER_RUN` | §3 | 1,000,000 (a target) |
| `SSP_AUDIT_DAYS` | audit retention | 365 |

Operational limits are configuration with these values, not market defaults; RULES.md rule 7 forbids inventing market values (charges, lot sizes, slippage, the risk-free rate, holidays), and none appears here. The admin changes the `settings` rows on the admin pages; the env values seed them only when a row is absent.

## 5. Tests that must exist

In `tests/app/db/`, `tests/core/results/`, `tests/core/adjust/` and `tests/python/` (RULES.md rule 12):

- **Migrations:** applied in order on an empty database; the release before's queries (kept as a fixture list) still run against the new schema; `strategy_versions` and `run_adjustments` refuse an `UPDATE` of their content.
- **The job queue:** two claimers never claim one job; a lapsed lease is reclaimed and counts an attempt; the per-user and global limits hold under concurrent claims; cancellation reaches a running job within a second.
- **The market-hours hold** (a test clock and fixture `market_sessions` and `exchange_holidays`): nothing is claimed between the open and the close of a trading day; a listed holiday holds nothing; a running run is requeued at the open with `requeues + 1` and no attempt counted, and its partial output is gone; a sweep stopped at the open resumes without rerunning a finished trial.
- **Adjustments:** for an intraday fixture strategy, the metrics of an adjustment equal those of the same filters applied inside the run (the class test that ANA-6 is exact); the slippage percentage reproduces a hand-computed P&L and charges to the paisa for a sell and a buy, under both scopes; the same settings applied twice give one row and one trial; a BTST strategy's day keys are refused.
- **Charges:** a rate row is chosen by the fill's IST date; overlapping rows are refused; ppb arithmetic matches [the reference's worked example](../reference/indian-market-costs-and-contracts.md) to the paisa.
- **The risk-free rate:** a day with no row in force gives unknown IV and Greeks; a later row applies from its date; the stale reminder appears after 7 days (the clock injected).
- **Parquet:** every file round-trips through Rust and pyarrow with identical values; a file with an unknown `ssp_schema` is refused; the equity downsampling keeps every fill second and each minute's last second.
- **Atomicity:** a run killed mid-write leaves only `.partial`, which a restart removes; a finished run's directory and row agree.
- **The feed's role:** connected as `ssp_feed`, reading `risk_free_rates` and `market_sessions` succeeds and every other table, and every write, is refused.
- **Isolation:** every repository function requires the caller and filters by its ownership, a share granted to it (reads of a shared run only) or the admin's read-only view (a test lists them and checks each; no write function accepts another owner's row, the admin's included).
- **Trials:** a deleted sweep's or run's trials still count in `strategy_trial_counts`, and their series are still readable.

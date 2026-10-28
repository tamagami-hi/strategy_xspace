# The data model: a plan

**Status: decided 2026-10-29 (STK-5, the engine's SPEC-3, SIM-4, SIM-5 and VAL-1); the tables, columns and file layouts below are the planning agent's build choices. Open: rows 20 (the capital base), 21 (sharing) and 23 (the slippage reference), each stored so that its answer needs no migration. Nothing is built.** Names follow [architecture.md](architecture.md); the routes that read these are in [http-api.md](http-api.md).

## 1. Postgres or files

| Lives in | What | Why |
| --- | --- | --- |
| **Postgres** (`ssp-postgres`) | accounts, sessions, audit, strategies and their versions, runs, jobs, sweeps, trials' metadata, analyses' metadata, lot sizes, charges, settings | small, relational, transactional; queried by owner and status; the job queue needs row locks; dumped before every deploy |
| **Parquet files** under `/app/data` | fills, trades, daily P&L, equity curves, events, trial return series, analysis tables | large, columnar, append-once, read by Rust (`parquet`/`arrow` crates) and Python (pyarrow, polars) without a copy through the database |
| **JSON files** under `/app/data` | per-run `metrics.json`, analysis figures (Plotly specs) and reports | read whole by the dashboard; a summary of each is copied into its Postgres row for listing and sorting |
| **The registry** under `/app/data/registry/` | security ids | durable, append-only, shared ([security-id-plan](../../market_data/next/security-id-plan.md) §3) |

**Money is integer paise everywhere it is stored** (SIM-5): `bigint` in Postgres, `i64` in Parquet. **Times are `i64` Unix milliseconds** (as tickvault records them) **plus an IST `date`** wherever a row belongs to a trading day, so a query never converts time zones to group by day.

## 2. The Postgres schema

Sketches, not final DDL. `id` columns are `uuid` (v7, time-ordered) unless stated; `created_at`/`updated_at` are `timestamptz`; `owner_id` is `uuid references users(id)`. Every user-owned table has an index on `(owner_id, created_at desc)`.

### Accounts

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
```

### Strategies

```
strategies          id, owner_id, name text, kind text check (kind in ('builder','python')), description text,
                    latest_version int, archived bool, created_at, updated_at
                    unique (owner_id, name)
strategy_versions   strategy_id, version int, owner_id, created_at, created_by,
                    spec jsonb null           -- builder: the document of strategy-spec.md, validated before insert
                    source_path text null     -- python: users/<owner>/strategies/<strategy_id>/<version>.py
                    source_sha256 bytea null, sdk_version text, schema_version int,
                    primary key (strategy_id, version)
                    -- immutable (SPEC-3): no UPDATE is ever issued; a trigger refuses one
```

### Runs and jobs

```
runs        id, owner_id, strategy_id, strategy_version int, name text,
            date_from date, date_to date, day_filter jsonb,                -- weekdays, DTE set, excluded days
            data_mode text check (data_mode in ('second','ohlc','hybrid')), timeframe text null,
            fill_model text, slippage_pct numeric null,                    -- SIM-1, SIM-3 (null = unset, shown so)
            capital_paise bigint null,                                     -- row 20: entered per run, null = P&L-only metrics
            risk_free_ppb bigint null,                                     -- annual rate for the Sharpe ratio; null = "Sharpe of P&L"
            holdout_spent bool default false,                              -- VAL-3: this run spent its family's hold-out
            cost_table_as_of timestamptz, cost_rows_unverified bool,       -- SIM-4: which admin rows were used
            status text check (status in ('queued','running','done','failed','cancelled')),
            sweep_id null, trial_index int null, parameters jsonb null,     -- set when the run is a trial
            metrics jsonb null,                                            -- the summary of metrics.json for lists
            days_total int, days_done int, error text null,
            created_at, started_at, finished_at, results_bytes bigint
            index (owner_id, status), index (sweep_id)
jobs        id, owner_id, kind text check (kind in ('builder_run','python_run','sweep','walk_forward',
                                            'analysis','transcode','registry_check')),
            target_id uuid,                       -- the run, sweep, analysis or day it works on
            status text check (status in ('queued','claimed','running','done','failed','cancelled')),
            priority int default 0, claimed_by text null, lease_until timestamptz null,
            attempts int default 0, max_attempts int default 3,
            progress jsonb,                       -- {"days_done":12,"days_total":60,"pnl_paise":…}, written ≤ 1/s
            cancel_requested bool default false, error text null,
            created_at, started_at, finished_at
            index (status, kind, priority desc, created_at)   -- the claim query
            index (owner_id, status)
```

A worker claims with `SELECT … WHERE status='queued' AND kind = ANY($kinds) ORDER BY priority DESC, created_at FOR UPDATE SKIP LOCKED LIMIT 1`, then sets `claimed`, `claimed_by`, `lease_until = now() + 60 s` and renews the lease every 20 s. A job whose lease lapsed is reclaimable (attempts + 1); after `max_attempts` it fails. The per-user and global limits of §4 are checked in the same transaction. `NOTIFY ssp_jobs` wakes the claimers on insert.

### Sweeps, trials and analyses

```
sweeps      id, owner_id, strategy_id, strategy_version int, kind text check (kind in ('grid','random','walk_forward')),
            grid jsonb,                            -- parameter names to value lists or ranges
            split jsonb null,                      -- walk-forward: in/out-of-sample windows, anchored or rolling
            objective text, trials_total int, trials_done int, status text, created_at, finished_at
trials      sweep_id, trial_index int, run_id uuid, parameters jsonb, is_oos bool, window int null,
            daily_path text,                       -- sweeps/<sweep_id>/trials/<trial_index>/daily.parquet
            summary jsonb, primary key (sweep_id, trial_index)
            -- every trial is kept, including failed ones (VAL-1); a failed trial keeps its error
strategy_trial_counts
            strategy_id, owner_id, trials_total bigint, updated_at
            -- every run of every version counts, sweeps or manual: the N that the deflated Sharpe ratio needs
analyses    id, owner_id, subject_kind text check (subject_kind in ('run','sweep','compare')), subject_ids uuid[],
            kind text,                             -- e.g. 'validation', 'monte_carlo', 'regimes', 'full'
            parameters jsonb, seed bigint,         -- every random procedure records its seed (VAL-1)
            status text, output_path text, summary jsonb, created_at, finished_at
```

### Admin tables (SIM-4)

The four admin tables are the simulator's ([simulator](../../engine/next/simulator.md) §2 and §6, which own their semantics); every row carries `source`, `verified bool default false`, `verified_by uuid null`, `verified_at null` and `note`, and is seeded from [the costs reference](../reference/indian-market-costs-and-contracts.md) unverified (SIM-4).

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
settings         key text primary key, value jsonb, updated_by uuid, updated_at
                 -- 'cache_budget_gib', 'max_jobs_per_user', 'max_builder_jobs', 'max_python_jobs',
                 -- 'max_replays_per_user', 'nightly_transcode_at', 'default_user_quota_bytes'
```

Rates are integers in **parts per billion** (`rate_ppb`): 0.1% is `1000000`, and NSE's IPFT of ₹0.01 a crore is `1`, which parts per million could not hold; no float touches a charge. A rate, session or brokerage row applies from its `effective_from` until the next row of the same key: a charge by the fill's IST date, a session by the trading date, a lot size by the **contract's expiry**. Brokerage is a plan a run chooses, or none, which shows brokerage as unset (rule 7).

### Migrations

Numbered SQL files in `migrations/` (`0001_accounts.sql`, `0002_strategies.sql`, …), embedded in `ssp-app` and applied at start under an advisory lock; `ssp-worker` only checks that the schema version is one it knows and refuses to start otherwise. **Every migration is readable by the previous release** (RULES.md rule 9): add a column in one release, start using it in the same one, drop the old one a release later; never rename in place. The deploy dumps the database first ([architecture](architecture.md) §7).

## 3. Files under `/app/data`

```
/app/data/
  registry/                                   the security-id registry (security-id-plan §3)
  users/<user_id>/
    strategies/<strategy_id>/<version>.py     a Python strategy's source, immutable (SPEC-3)
    runs/<run_id>/
      fills.parquet  trades.parquet  daily.parquet  equity.parquet  events.parquet
      metrics.json                            the per-run metrics (analytics-plan §2)
      run.json                                the run's full configuration, the cost rows used, the code's hash
    sweeps/<sweep_id>/
      trials/<trial_index>/daily.parquet      every trial's daily P&L series (VAL-1)
      summary.parquet                         one row per trial: parameters and headline metrics
    analyses/<analysis_id>/
      figures/<name>.json                     Plotly figure specifications (the engine's ANA-3)
      tables/<name>.parquet
      report.json                             the analysis's numbers, each with its sample size and interval (ANA-2)
  tmp/                                        a job's scratch, removed when it ends
```

A run's directory is written under `runs/.<run_id>.partial/` and renamed when complete, so a crash never leaves a half run that looks finished.

### Parquet schemas

All files carry a key-value metadata entry `ssp_schema` (an integer) so a reader refuses a version it does not know. `ts` is `i64` Unix ms; `date` is the IST trading date (`date32`); money is `i64` paise; `security_id` is `u32` (SID-2).

**`fills.parquet`**, one row per fill:

| column | type | meaning |
| --- | --- | --- |
| `fill_id` | u32 | sequence within the run |
| `ts`, `date` | i64, date32 | the second the fill happened (*t + 1*, SIM-1) |
| `decision_ts` | i64 | the second the order was decided (*t*) |
| `security_id`, `leg` | u32, u16 | what was traded; the builder leg (or the Python order's tag index) |
| `side` | i8 | +1 buy, −1 sell |
| `quantity` | i64 | units (lots × lot size) |
| `lots`, `lot_size` | i32, i32 | as the admin table gave them, with `lot_size_verified` (bool) |
| `fill_price` | i64 | paise, from the fill model |
| `decision_ltp`, `decision_bid`, `decision_ask` | i64 | the decision second's prices, all three kept (row 23) |
| `spread_slippage` | i64 | paise, (fill − reference) × quantity against the trader (SIM-2) |
| `extra_slippage` | i64 null | paise, from the strategy's slippage % (SIM-3); null when unset |
| `charges` | i64 | paise, the sum of the components below |
| `stt`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `gst`, `brokerage` | i64 | paise each |
| `reason` | dictionary string | `entry`, `stop_loss`, `target`, `trail`, `time_exit`, `overall_sl`, `re_entry`, `expiry`, `signal`, … |

**`trades.parquet`**, one row per round trip (entry to exit of one leg instance): `trade_id u32`, `leg u16`, `security_id u32`, `underlying` string, `option_type` (CE/PE/null), `strike` i64 null, `expiry` date32 null, `dte` i16 (calendar days from entry date to expiry; trading-day DTE in `dte_trading` i16), `entry_ts`, `exit_ts`, `entry_date`, `weekday` i8, `side`, `quantity`, `entry_price`, `exit_price`, `gross_pnl`, `spread_slippage`, `extra_slippage`, `charges`, `net_pnl` (all i64 paise), `mae`, `mfe` (i64 paise, worst and best open P&L during the trade), `holding_seconds` i32, `exit_reason`, `re_entry_count` i16.

**`daily.parquet`**, one row per day that the run covered, including days with no trade: `date`, `traded` bool, `trades` i32, `gross_pnl`, `spread_slippage`, `extra_slippage`, `charges`, `net_pnl`, `max_open_profit`, `max_open_loss` (the day's best and worst mark-to-market, i64 paise), `max_profit_ts`, `max_loss_ts`, `dte_nearest` i16, `weekday` i8, `vix_open`, `vix_close` (i64 ×100), `spot_open`, `spot_close` (paise), `gaps` i32 (seconds missing inside the strategy's window), `data_source` (`store`/`archive`/`candles`).

**`equity.parquet`**, the mark-to-market curve. Per second for 60 days would be ~1.4 million rows per run, so it is **downsampled: one row per minute (the minute's last second), plus every second on which a fill happened, plus each day's first and last second.** Columns: `ts`, `date`, `realised`, `unrealised`, `equity` (i64 paise, cumulative from the run's start), `open_positions` i16. The full per-second curve of one day is computed again on demand from the replay (the replay viewer), never stored.

**`events.parquet`**, the decision log: `ts`, `date`, `kind` (`condition_true`, `order`, `skip_filter`, `re_entry_armed`, `gap`, `warning`, …), `leg` u16 null, `security_id` u32 null, `detail` (JSON string). It is what the trade list's "why" column reads, and it is capped (`SSP_MAX_EVENTS_PER_RUN`, a target of 1 million rows) with a final `events_truncated` event when cut.

**Trial `daily.parquet`**: `date`, `net_pnl`, `gross_pnl`, `trades` only, so a sweep of 1,000 trials over 60 days is 60,000 small rows, enough for the deflated Sharpe ratio and the probability of backtest overfitting ([analytics-plan](../../engine/next/analytics-plan.md)).

### Retention and quotas

- A user's storage is the sum of their `runs.results_bytes`, sweeps and analyses, kept in Postgres as files are written. **A quota** (`users.storage_quota_bytes`, else the `default_user_quota_bytes` setting, which the admin sets; no default is invented, so with none set there is no quota) refuses new jobs when exceeded, with a message naming the usage.
- **Nothing is deleted automatically.** A user deletes their own runs, sweeps and analyses (the database rows and the directory together, in that order of a transaction then a rename to `.deleted/` and removal); a run that a sweep or an analysis cites can only be deleted with it.
- **Trials are never deleted on their own** while their strategy exists (VAL-1): deleting a sweep keeps its trials' count in `strategy_trial_counts`, so the next deflated Sharpe ratio still counts them.

## 4. Configuration and limits

| Setting (env at first start → `settings` row after) | Meaning | Value |
| --- | --- | --- |
| `SSP_MAX_JOBS_PER_USER` → `max_jobs_per_user` | running jobs per user; the rest queue | 1 ([architecture](architecture.md) §6) |
| `SSP_MAX_BUILDER_JOBS` → `max_builder_jobs` | builder runs at once, all users | 2 |
| `SSP_MAX_PYTHON_JOBS` → `max_python_jobs` | Python children at once | 2 |
| `SSP_MAX_REPLAYS_PER_USER` → `max_replays_per_user` | live replay sessions per user | 1 |
| `SSP_CACHE_BUDGET_GIB` → `cache_budget_gib` | the replay store's budget (CACHE-3) | none: unset means the store is unconfigured and days replay from the archive |
| `SSP_SESSION_DAYS` | app session length (ACC-1) | 7 |
| `SSP_WORKER_CPU_SECONDS`, `SSP_WORKER_MEMORY_MIB`, `SSP_WORKER_WALL_SECONDS` | each Python child's limits (PY-2) | targets set by the build after measuring; no value is invented here |
| `SSP_MAX_EVENTS_PER_RUN` | §3 | 1,000,000 (a target) |
| `SSP_AUDIT_DAYS` | audit retention | 365 |

Operational limits are configuration with these values, not market defaults; RULES.md rule 7 forbids inventing market values (charges, lot sizes, slippage), and none appears here. The admin changes the `settings` rows on the admin pages; the env values seed them only when a row is absent.

## 5. Tests that must exist

In `tests/app/db/`, `tests/core/results/` and `tests/python/` (RULES.md rule 12):

- **Migrations:** applied in order on an empty database; the release before's queries (kept as a fixture list) still run against the new schema; `strategy_versions` refuses an `UPDATE`.
- **The job queue:** two claimers never claim one job; a lapsed lease is reclaimed and counts an attempt; the per-user and global limits hold under concurrent claims; cancellation reaches a running job within a second.
- **Charges:** a rate row is chosen by the fill's IST date; overlapping rows are refused; ppm arithmetic matches [the reference's worked example](../reference/indian-market-costs-and-contracts.md) to the paisa.
- **Parquet:** every file round-trips through Rust and pyarrow with identical values; a file with an unknown `ssp_schema` is refused; the equity downsampling keeps every fill second and each minute's last second.
- **Atomicity:** a run killed mid-write leaves only `.partial`, which a restart removes; a finished run's directory and row agree.
- **Isolation:** every repository function requires an owner and filters by it (a test lists them and checks each).
- **Trials:** a deleted sweep's trials still count in `strategy_trial_counts`.

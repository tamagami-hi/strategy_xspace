# The data model: a plan

**Status: decided 2026-10-29 (STK-5, PRJ-6, ACC-5, the engine's ENG-3, ENG-8, ENG-9, SPEC-3, SIM-2, SIM-3, SIM-4, SIM-5, ANA-6, ANA-7, VAL-1 and VAL-3); the tables, columns and file layouts below are the planning agent's build choices, revised after the readiness reviews of 2026-10-29. Row 28 (schema-1 index days) is open, its conservative reading stored as each day's `axis_untrusted` status. Nothing is built.** Names follow [architecture.md](architecture.md); the routes that read these are in [http-api.md](http-api.md).

## 1. Postgres or files

| Lives in | What | Why |
| --- | --- | --- |
| **Postgres** (`ssp-postgres`, database `strategy_space`) | accounts, sessions, audit, shares, strategies and their versions, runs (trial runs among them), adjustments, jobs, sweeps, hold-outs, the trial ledger, analyses' metadata, lot sizes, charges, brokerage plans, sessions, holidays, market events, the risk-free rate, settings | small, relational, transactional; queried by owner and status; the job queue needs row locks; dumped before every deploy |
| **Parquet files** under `/app/data` | fills, trades, daily P&L, equity curves, events, adjusted daily series, trial return series, the per-day market table, analysis tables | large, columnar, append-once, read by Rust (`parquet`/`arrow` crates) and Python (pyarrow, polars) without a copy through the database |
| **JSON files** under `/app/data` | per-run and per-adjustment `metrics.json`, analysis figures (Plotly specs) and reports | read whole by the dashboard; a summary of each is copied into its Postgres row for listing and sorting |
| **The registry** under `/app/data/registry/` | security ids | durable, append-only, shared ([security-id-plan](../../market_data/next/security-id-plan.md) §3) |

**Money is integer paise everywhere it is stored** (SIM-5): `bigint` in Postgres, `i64` in Parquet. **The one exception is a fill's charge components and their sums below a day,** which are kept exact in **nano-paise** (paise × 10⁹: a `rate_ppb × turnover_paise` product, never rounded), `decimal(38,0)` in Parquet; a day's charges are rounded to paise per segment by the rule of [simulator](../../engine/next/simulator.md) §6, and every total above a day is a sum of those paise. **Times are `i64` Unix milliseconds** (as tickvault records them) **plus an IST `date`** wherever a row belongs to a trading day, so a query never converts time zones to group by day.

## 2. The Postgres schema

Sketches, not final DDL. `id` columns are `uuid` (v7, time-ordered) unless stated; `created_at`/`updated_at` are `timestamptz`; `owner_id` is `uuid references users(id)`. Every user-owned table has an index on `(owner_id, created_at desc)`.

### Accounts and sharing

```
users            id, username text unique (lower-cased), email text unique (lower-cased, the bound Google email),
                 role text check (role in ('admin','user')), password_hash text, must_change_password bool,
                 active bool, storage_quota_bytes bigint null, created_at, updated_at, last_login_at
sessions         id_hash bytea primary key (SHA-256 of the cookie value), user_id,
                 csrf_token text,           -- 256 random bits, base64url, stored as is: auth/me returns it (accounts-and-access §5)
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

Every strategy is a builder document (ENG-2): there is no code strategy and no source file. **The document carries no id, version, owner or data mode** ([strategy-spec](../../engine/next/strategy-spec.md) §2): the first three are the rows' columns (UUIDs and integers), the data mode is the run's, and a document containing any of them is refused (`400 validation_failed`). So a copy inserts the source version's `spec` unchanged. **A copy** (`POST /strategies/{id}/copy`) inserts a strategy owned by the receiver whose version 1 is the source version's `spec`, with `copied_from_*` naming it; a name already taken by the receiver gets " (copy)", then " (copy 2)", and so on. The copy has its own trial count from zero, since its family is the receiver's (VAL-1).

### Runs, adjustments and jobs

```
runs        id, owner_id, strategy_id, strategy_version int, name text,
            kind text check (kind in ('run','trial')) default 'run',
            date_from date, date_to date,
            data_mode text check (data_mode in ('per_second','ohlc','hybrid')),   -- ENG-3: the run's, not the strategy's
            bar_timeframe text null check (bar_timeframe in ('1m','3m','5m','10m','15m','30m','60m','1d')),
                                                      -- required for ohlc and hybrid, null for per_second
            fill_model text check (fill_model in ('next_touch','same_touch','ltp','next_bar_open')),   -- SIM-1, simulator §4
            capital_paise bigint null,                -- ANA-7: entered per run, null = P&L-only metrics
            brokerage_plan_id bigint null references brokerage_plans(id),   -- null: net P&L is labelled "excl. brokerage"
            include_untrusted_days bool default false,   -- row 28: schema-1 index days are left out unless asked for
            rate_table_as_of timestamptz null,        -- ENG-8: the risk_free_rates as read; the rows used are in run.json
            holdout_spent bool default false,         -- VAL-3: this run is its hold-out's one spend
            cost_table_as_of timestamptz, cost_rows_unverified bool,       -- SIM-4: which admin rows were used
            status text check (status in ('queued','running','done','failed','cancelled')),
                                                      -- mirrors its job's status, written in the same transaction
            sweep_id null, trial_index int null, parameters jsonb null,     -- set when kind = 'trial'
            is_oos bool null, window int null,        -- a walk-forward trial: out of sample, and its window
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
jobs        id, owner_id null,                    -- null for the system jobs transcode and registry_check
            kind text check (kind in ('builder_run','sweep','walk_forward',
                                      'analysis','transcode','registry_check')),
            target jsonb,                         -- {"run_id"}, {"sweep_id"}, {"analysis_id"}, {"dates":["2026-10-28"]}, or {} for registry_check
            status text check (status in ('queued','claimed','running','done','failed','cancelled')),
                                                  -- the truth for execution: claimed when a runner takes it, running once it
                                                  -- has started work, then done, failed or cancelled; runs.status mirrors it
            last_reason text null,                -- why it last changed state: 'requeued_at_open', 'awaiting_registration',
                                                  -- 'lease_lapsed', 'cancel_requested', …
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
  "vix": { "op": "above", "value_x100": 1500, "at": "entry", "origin": null },
  "dte": [0, 1, 2], "weekdays": ["mon", "tue", "wed", "thu", "fri"],
  "excluded_dates": ["2026-08-15"], "regimes": { "vix_bucket": ["low", "mid"] } }
```

`slippage_pct_ppb` is the percentage of the premium in parts per billion (0.5% is `5000000`); `slippage_scope` is `every_fill`, `entry_only` or `exit_only` (SIM-3: a new run starts with `every_fill`, and the dashboard offers all three). `vix.op` `above` keeps a day whose VIX is greater than the value and `below` one whose VIX is lower; `vix.at` is `entry` (the day's first entry second) or `day_open`; `vix.origin` (optional) is `null` for NIFTY's chain file, VIX's canonical source, or another index whose chain file supplies VIX (strategy-spec §3); a day exactly at the value, or with VIX unknown at that second, is not kept (rule 5). For a BTST or positional strategy the day keys are refused (`validation_failed`): its filters ran inside the test and only the slippage keys apply.

**The claim.** A runner claims with `SELECT … WHERE status='queued' AND kind = ANY($kinds) ORDER BY priority DESC, created_at FOR UPDATE SKIP LOCKED LIMIT 1`, then sets `claimed`, `claimed_by`, `lease_until = now() + 60 s` and renews the lease every 20 s. A job whose lease lapsed is reclaimable (attempts + 1); after `max_attempts` it fails. The per-user and global limits of §4 are checked in the same transaction. `NOTIFY ssp_jobs` wakes the claimers on insert. **The claim query is not run while the market is open** (PRJ-6, [architecture](architecture.md) §3), and at the open each runner returns its running jobs to `queued` (`requeues + 1`, `last_reason = 'requeued_at_open'`, no attempt counted), after removing their partial output; a sweep's or walk-forward's finished trial runs keep their rows and are skipped when it resumes. **A run's job is not claimed until the registry covers its range** (`registry_check`, [architecture](architecture.md) §3); it stays `queued` with `last_reason = 'awaiting_registration'`.

### Sweeps, the trial ledger and analyses

```
sweeps        id, owner_id, strategy_id, strategy_version int,
              kind text check (kind in ('grid','random','walk_forward')),
              search text check (search in ('grid','random')),   -- the search itself; a walk-forward's inner search
              parameters jsonb,                      -- the strategy's declared parameters (strategy-spec §2) and the values
                                                     -- each may take, as resolved from the version; never a document path
              samples int null, seed numeric(20,0) null,   -- random search only; the seed is stored, never drawn again
              split jsonb null,                      -- walk-forward: in/out-of-sample windows, anchored or rolling
              objective text,                        -- a metric key marked "objective" in analytics-plan §2
              run_fields jsonb,                      -- data_mode, bar_timeframe, fill_model, capital, brokerage plan, range
              trials_total int, trials_done int, status text, created_at, finished_at
              -- each trial is a runs row (kind = 'trial', sweep_id, trial_index, parameters), kept even when it failed
trial_ledger  id, owner_id, strategy_id, from_date date, to_date date, data_mode text,
                                                     -- the family: one strategy over one data range and mode (analytics-plan §4)
              source text check (source in ('run','sweep_trial','adjustment')),
              run_id uuid null, sweep_id uuid null, trial_index int null, adjustment_id uuid null,
              daily_path text,                       -- the trial's daily P&L series
              created_at
              index (strategy_id, from_date, to_date, data_mode, created_at)
              -- one row per trial of a family, whatever made it (VAL-1); never deleted while the strategy exists
family_trial_counts
              strategy_id, from_date, to_date, data_mode, owner_id, trials_total bigint, updated_at
              primary key (strategy_id, from_date, to_date, data_mode)
              -- the count of trial_ledger per family, kept for speed: the N that the deflated Sharpe ratio needs
holdouts      id, owner_id, strategy_id, from_date date, to_date date,   -- VAL-3: the most recent part of the range
              locked_at timestamptz, spent_at timestamptz null, spent_run_id uuid null references runs(id)
              unique (strategy_id) where spent_at is null           -- one locked hold-out per strategy at a time
analyses      id, owner_id, subject_kind text check (subject_kind in ('run','sweep','compare')), subject_ids uuid[],
              adjustment_id uuid null,               -- the adjustment of a run it analyses; null = the base view
              kind text,                             -- 'full' after every run (PY-2); 'validation', 'monte_carlo', 'regimes' on request
              automatic bool,                        -- queued by a run, sweep, walk-forward or adjustment; false when a user asked
              parameters jsonb,
              seed numeric(20,0),                    -- an unsigned 64-bit seed (analytics-worker §4): derived from the run's
                                                     -- or the sweep's id when not given, recorded either way (VAL-1)
              status text, output_path text, summary jsonb, created_at, finished_at
```

**What counts as a trial:** a finished run (its base view's daily series), each sweep and walk-forward trial run, and each adjustment whose settings are new for its run (its view's daily series): choosing a VIX threshold after seeing the results is a search like a sweep (ANA-6). Applying settings a run already has records nothing new. Each trial is counted in its family: the strategy with the run's `date_from`, `date_to` and `data_mode`.

**The hold-out** (VAL-3). The owner locks the most recent part of a strategy's range (`POST /strategies/{id}/holdout`, [http-api](http-api.md) §5). While it is locked and unspent, a run, sweep or walk-forward of that strategy (any version) whose range touches it is refused (`409 holdout_locked`), and no file or analysis reads its days. Spending it (`POST /holdouts/{id}/spend`) runs one final configuration over it once, as a run with `holdout_spent = true`; a second spend is `409 conflict`. It cannot be unlocked unspent, only spent.

### Admin tables (SIM-4, ENG-8, PRJ-6)

The four simulator tables are the simulator's ([simulator](../../engine/next/simulator.md) §2 and §6, which own their semantics); every row carries `source`, `verified bool default false`, `verified_by uuid null`, `verified_at null` and `note`, and is seeded from [the costs reference](../reference/indian-market-costs-and-contracts.md) unverified (SIM-4).

```
market_sessions  id bigserial, exchange text ('NSE','BSE'), segment text ('fo','cm'),
                 open time, close time, expiring_index_close time null, effective_from date
                 unique (exchange, segment, effective_from)
lot_sizes        id bigserial, underlying text, instrument_kind text
                   check (instrument_kind in ('index_option','index_future','stock_future','equity')),
                 lot_size int, first_expiry date        -- applies to contracts expiring on or after it (a lot is the contract's, not the day's)
                 unique (underlying, instrument_kind, first_expiry)
charge_rates     id bigserial, exchange text ('NSE','BSE'),
                 instrument_kind text check (… in ('index_option','index_future','stock_future',
                                                    'equity_intraday','equity_delivery')),
                 component text check (component in ('stt','stt_on_exercise','exchange_txn','sebi_fee',
                                                      'stamp_duty','ipft','clearing','gst')),
                 side text check (side in ('buy','sell','both')),
                 basis text check (basis in ('premium_turnover','turnover','settlement_value','charges')),
                 rate_ppb bigint, applies_to text[] null, effective_from date
                 unique (exchange, instrument_kind, component, side, effective_from)
brokerage_plans  id bigserial, name text, instrument_kind text, per_order_paise bigint null, pct_ppb bigint null,
                 cap_paise bigint null, effective_from date
                 unique (name, instrument_kind, effective_from)
                 -- the formula combining the three is simulator §6's; entered by the admin, never seeded
risk_free_rates  id bigserial, effective_from date unique,
                 rate_ppb bigint,                        -- the RBI repo rate, annual: 5.50% is 55000000 (ENG-8)
                 entered_by uuid, entered_at timestamptz, note text
exchange_holidays
                 id bigserial, date date, exchange text ('NSE','BSE'), description text,
                 source text, entered_by uuid, entered_at timestamptz
                 unique (date, exchange)
market_events    id bigserial, date date, kind text check (kind in ('budget','policy','election','results','other')),
                 description text, source text, entered_by uuid, entered_at timestamptz
                 unique (date, kind, description)
                 -- the event calendar analytics-plan §3 breaks results down by; entered by the admin, never seeded
settings         key text primary key, value jsonb, updated_by uuid, updated_at
                 -- 'cache_budget_gib', 'max_jobs_per_user', 'max_builder_jobs', 'max_analysis_jobs',
                 -- 'max_replays_per_user', 'max_trials_per_sweep', 'max_queued_jobs_per_user', 'default_user_quota_bytes'
```

Rates are integers in **parts per billion** (`rate_ppb`): 0.1% is `1000000`, and NSE's IPFT of ₹0.01 a crore is `1`, which parts per million could not hold; no float touches a charge. A rate, session or brokerage row applies from its `effective_from` until the next row of the same key: a charge by the fill's IST date, a session by the trading date, a lot size by the **contract's expiry**, a risk-free rate by the trading date. Brokerage is a plan a run chooses (`runs.brokerage_plan_id`), or none, in which case net P&L is labelled **"excl. brokerage"** everywhere it is shown (rule 7).

**`risk_free_rates`** starts empty and is never seeded or fetched (ENG-8, rule 7): the admin enters the repo rate in force from the archive's first day, and every change after. A day with no row in force has no IV and no Greeks. A row's rate is changed only by a new row or by a correction the audit log records; a run records `rate_table_as_of`, so a run made before a correction is known to have used the old value. **The reminder:** when the newest row's `entered_at` is more than 7 days old, the admin's `auth/me` carries a `risk_free_rate_stale` reminder and the dashboard shows it on every page ([dashboard](dashboard.md) §11). Entering the same rate again is how the admin confirms it is still current. **`ssp-feed` reads this table and `market_sessions`** for the IV and Greeks of its chains, through the role `ssp_feed`, which has `SELECT` on those two tables and nothing else ([architecture](architecture.md) §7); it reloads them every minute, so a rate entered on the admin page reaches the feed within a minute.

**`exchange_holidays`** starts empty and is entered by the admin. The market-hours hold (PRJ-6) treats every weekday as a trading day unless an `NSE` row lists it, so an empty table holds work on every weekday's session, the conservative reading. Past days come from the data (the calendar), never from this table.

### Seeds

`migrations/0002_seed_costs.sql` inserts the rows below, every one with `verified = false`, its `source` the circular [the costs reference](../reference/indian-market-costs-and-contracts.md) cites and its `note` that section's number; the admin verifies or corrects each (SIM-4). Rates are in ppb (1% = 10,000,000; ₹1 a crore = 100). Nothing else is seeded: `brokerage_plans`, `risk_free_rates`, `exchange_holidays`, `market_events` and stock lot sizes start empty (rule 7), and stock lot sizes are entered from NSE's `fo_mktlots.csv` on the admin's costs page (the reference §7: "read them, do not type them").

| Table | Rows (exchange, kind, side, effective from → value) |
| --- | --- |
| `market_sessions` (§8 of the reference) | NSE and BSE `fo`: 2024-10-01 09:15–15:30; 2026-08-03 09:15–15:40; 2026-12-07 09:15–15:45 with `expiring_index_close` 15:30. NSE `cm` (F&O stocks' continuous session): 2024-10-01 09:15–15:30; 2026-08-03 09:15–15:15; 2026-12-07 09:15–15:30 |
| `lot_sizes`, index options and futures (§7) | by `first_expiry`: NIFTY 75 from 2025-01-02, 65 from 2026-01-06; BANKNIFTY 35 from 2025-07-31, 30 from 2026-01-27; FINNIFTY 65 from 2025-02-27, 60 from 2026-01-27; MIDCPNIFTY 140 from 2025-07-31, 120 from 2026-01-27; SENSEX 20 from 2025-01-07 (secondary source), 25 from 2027-01-01; BANKEX 30 from 2025-02-01 |
| `charge_rates`, STT (§1) | option sale on premium: 1,000,000 from 2024-10-01, 1,500,000 from 2026-04-01; option exercised (`stt_on_exercise`, buyer, settlement value): 1,250,000 from 2024-10-01, 1,500,000 from 2026-04-01; future sale: 200,000 from 2024-10-01, 500,000 from 2026-04-01; equity intraday sale 250,000; equity delivery both sides 1,000,000 (both from 2024-10-01) |
| `charge_rates`, exchange transaction and IPFT, NSE (§2, §3) | options on premium: `exchange_txn` 350,300 and `ipft` 5,000 from 2024-10-01, then 355,299 and 1 from 2026-03-01; futures: 17,300 and 1,000, then 18,299 and 1; cash: 29,700 and 1,000, then 30,699 and 1 |
| `charge_rates`, exchange transaction, BSE (§2) | SENSEX and BANKEX options on premium 325,000 from 2024-10-01; index and stock futures 0; equity cash 37,500 from 2022-12-01 |
| `charge_rates`, SEBI fee and stamp duty (§3, §4) | `sebi_fee` 1,000 on turnover (premium for options), both sides, from 2019-04-01; `stamp_duty` buyer: options on premium 30,000, futures 20,000, equity intraday 30,000, equity delivery 150,000, all from 2020-07-01 |
| `charge_rates`, GST (§5) | 180,000,000 on the sum of brokerage, exchange transaction, SEBI fee, IPFT and clearing, from 2024-10-01; none on STT or stamp duty |

### Migrations

Numbered SQL files in `migrations/`: `0001_init.sql` (every table above), `0002_seed_costs.sql` (the seeds), then one file per later change, never edited once released. They are embedded in `ssp-app` with `sqlx::migrate!` and applied at start under its advisory lock; the schema version is sqlx's `_sqlx_migrations` table. `ssp-worker` only checks that the newest applied version is one it knows and refuses to start otherwise. **Every migration is readable by the previous release** (RULES.md rule 9): add a column in one release, start using it in the same one, drop the old one a release later; never rename in place. The deploy dumps the database first ([architecture](architecture.md) §7).

## 3. Files under `/app/data`

```
/app/data/
  registry/                                   the security-id registry (security-id-plan §3)
  market/daily/<UNDERLYING>.parquet           the per-day market table, written by registry_check (below)
  users/<user_id>/
    runs/<run_id>/
      fills.parquet  trades.parquet  daily.parquet  equity.parquet  events.parquet   as executed
      metrics.json                            the base view's metrics (analytics-plan §2)
      run.json                                the run's full configuration, the cost, brokerage and risk_free_rates rows used
                                              (their ids and values), the days left out and why, the code's hash
      analysis/<adjustment_id|base>/          one per view: the base view, then each adjustment (PY-2)
        view/                                 written by Rust before the analysis is queued
          view.json  daily.parquet  trades.parquet
        report.json                           the analysis's numbers, each with its sample size and interval (ANA-2)
        tables/<name>.parquet
        figures/<name>.json                   Plotly figure specifications (the engine's ANA-3)
        manifest.json                         inputs and their hashes, seeds, library versions, wall times
      (a trial run's directory holds fills.parquet, trades.parquet, daily.parquet and metrics.json only:
       no equity curve, and events.parquet only when it failed)
    sweeps/<sweep_id>/                        a sweep or a walk-forward; its trials are runs (above)
      summary.parquet                         one row per trial: run_id, parameters and headline metrics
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
| `spread_slippage` | i64 | paise, (fill − decision LTP) × quantity against the trader (SIM-2) |
| `charges` | decimal(38,0) | nano-paise, the exact sum of the components below, at `fill_price` |
| `stt`, `stt_on_exercise`, `exchange_txn`, `sebi_fee`, `stamp_duty`, `ipft`, `clearing`, `brokerage`, `gst` | decimal(38,0) | nano-paise each, exact (`rate_ppb × turnover_paise`; GST on the unrounded components, simulator §6) |
| `fill_delay_seconds` | i32 | seconds after *t + 1* the fill waited for a usable touch (0 normally; simulator §4) |
| `filled_at_decision_touch` | bool | an exit with no usable touch from *t + 1* to the close, filled at the decision second's own touch (simulator §4) |
| `unfilled_at_close` | bool | an exit with no usable touch at all: not filled, valued at the last LTP captured at or after the decision, flagged (simulator §4) |
| `displayed_qty` | i64 null | the quantity shown at the touch at the fill second |
| `exceeded_displayed_qty` | bool | the order was larger than `displayed_qty` (filled whole, flagged; simulator §4) |
| `settlement_approximate` | bool | an expiry settlement priced by the archive's proxy (simulator §9) |
| `reason` | dictionary string | `entry`, `stop_loss`, `target`, `trail`, `time_exit`, `overall_sl`, `re_entry`, `expiry`, `signal`, … |

The decision second's mid is not stored: it is `(decision_bid + decision_ask) / 2` when both are known.

**`trades.parquet`**, one row per round trip (entry to exit of one leg instance): `trade_id u32`, `leg u16`, `security_id u32`, `underlying` string, `option_type` (CE/PE/null), `strike` i64 null, `expiry` date32 null, `dte` i16 (calendar days from the entry date to the expiry, ENG-9), `entry_ts`, `exit_ts`, `entry_date`, `weekday` i8, `side`, `quantity`, `entry_price`, `exit_price`, `gross_pnl`, `spread_slippage` (i64 paise), `charges`, `net_pnl` (decimal(38,0) nano-paise, exact; all as executed), `mae`, `mfe` (i64 paise, worst and best open P&L during the trade), `holding_seconds` i32, `exit_reason`, `re_entry_count` i16, `entry_fill_id`, `exit_fill_id` (u32). Under a view the trade list is recomputed from its fills, with a `pct_slippage` column and `charges` and `net_pnl` at the adjusted prices.

**`daily.parquet`**, one row per day that the run covered, including days with no trade: `date`, `status` (`traded`, `no_trade`, `no_data`, `axis_untrusted` for a schema-1 index day left out (row 28), and `filtered` only for a BTST or positional strategy's in-run filters), `trades` i32, `gross_pnl`, `spread_slippage`, `charges` (rounded to paise per segment, simulator §6), `net_pnl` (i64 paise, before any view), `max_open_profit`, `max_open_loss` (the day's best and worst mark-to-market, i64 paise), `max_profit_ts`, `max_loss_ts`, `dte_nearest` i16, `weekday` (`mon`…`fri`), `first_entry_ts` i64 null, `vix_open`, `vix_entry`, `vix_close` (i64 ×100; `vix_open` is VIX at the first captured second at or after the session's open, `vix_entry` at the day's first entry second, null with no entry or when unknown), `regime_labels` (map from label kind to the label at the entry second, causal only, ANA-5), `spot_open`, `spot_close` (paise), `gaps` i32 (seconds missing inside the strategy's window), `data_source` (`store`/`archive`/`candles`). These are the values a view filters on, so nothing it needs requires the test again.

**A view's `view/daily.parquet` and `view/trades.parquet`** are [analytics-worker](../../engine/next/analytics-worker.md) §3's: one row per session day of the run's range, kept or not, with `kept`, the reason a day was removed and the daily columns with the slippage percentage applied (a kept day without a trade has zero P&L, a flat day as ANA-4 counts it); and the kept days' trades with the percentage applied and their charges recomputed. The view's `daily.parquet` is also its trial's series in the ledger.

**`equity.parquet`**, the mark-to-market curve as executed. Per second for 60 days would be ~1.4 million rows per run, so it is **downsampled: one row per minute (the minute's last second), plus every second on which a fill happened, plus each day's first and last second.** Columns: `ts`, `date`, `realised`, `unrealised`, `equity` (i64 paise, cumulative from the run's start), `open_positions` i16. Under a view the curve is recomputed on request from it and the view's fills (a removed day contributes nothing). The full per-second curve of one day is computed again on demand from the replay (the replay viewer), never stored.

**`events.parquet`**, the decision log: `ts`, `date`, `kind` (`condition_true`, `order`, `skip_filter`, `re_entry_armed`, `gap`, `warning`, …), `leg` u16 null, `security_id` u32 null, `detail` (JSON string). It is what the trade list's "why" column reads, and it is capped (`SSP_MAX_EVENTS_PER_RUN`, a target of 1 million rows) with a final `events_truncated` event when cut.

**A trial run's files** are a run's (`fills`, `trades`, `daily`), so an adjustment applies to a trial exactly as to a run; the sweep's `summary.parquet` holds one row per trial for the heatmaps, and the ledger points at each trial's `daily.parquet`, enough for the deflated Sharpe ratio and the probability of backtest overfitting ([analytics-plan](../../engine/next/analytics-plan.md)).

**The per-day market table** (`market/daily/<UNDERLYING>.parquet`, the analytics plan's S table), one row per archived trading day of an index, read by the analyses so the worker never opens the archive. It is written by `registry_check`, not by `transcode`, so it exists whatever the store's budget. Its columns are [analytics-plan](../../engine/next/analytics-plan.md) §1's, which owns them: `date`, `spot_open`, `spot_close`, `vix_open`, `vix_close`, `realised_var_1s` (the unannualised variance of the spot's 1-second log returns inside the session), `atm_iv_open`, `atm_iv_close` (null when unknown). The ATM IVs use the risk-free rate in force (ENG-8), so a day whose rate row is added or corrected is written again.

### Retention and quotas

- A user's storage is the sum of their `runs.results_bytes` (views and analyses included), sweeps and analyses, kept in Postgres as files are written. **A quota** (`users.storage_quota_bytes`, else the `default_user_quota_bytes` setting, which the admin sets; no default is invented, so with none set there is no quota) refuses new jobs when exceeded, with a message naming the usage.
- **Nothing is deleted automatically.** A user deletes their own runs, sweeps and analyses (the database rows and the directory together, in that order of a transaction then a rename to `.deleted/` and removal); a run that a sweep or an analysis cites can only be deleted with it. Deleting a run removes its shares and adjustments with it; a copy of a strategy is independent of its source and survives it.
- **Trials are never deleted on their own** while their strategy exists (VAL-1): deleting a run, a sweep (with its trial runs) or an adjustment keeps its `trial_ledger` row (its series is kept under `users/<user_id>/trials/<trial_id>.parquet`), so the next deflated Sharpe ratio still counts it.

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
| `SSP_MAX_TRIALS_PER_SWEEP` → `max_trials_per_sweep` | trials in one sweep or walk-forward; above it `413 too_large` | 5,000 (a target) |
| `max_queued_jobs_per_user` (a `settings` row only) | jobs a user may have queued at once; above it `409 limit_reached` | 50 |
| `SSP_AUDIT_DAYS` | audit retention | 365 |

Operational limits are configuration with these values, not market defaults; RULES.md rule 7 forbids inventing market values (charges, lot sizes, slippage, the risk-free rate, holidays), and none appears here. The admin changes the `settings` rows on the admin pages; the env values seed them only when a row is absent.

## 5. Tests that must exist

In `tests/integration/app/` (against a Postgres), `tests/unit/core/results.rs`, `tests/unit/core/adjust.rs` and `tests/python/` (RULES.md rule 12):

- **Migrations:** applied in order on an empty database; the release before's queries (kept as a fixture list) still run against the new schema; `strategy_versions` and `run_adjustments` refuse an `UPDATE` of their content.
- **The job queue:** two claimers never claim one job; a lapsed lease is reclaimed and counts an attempt; the per-user and global limits hold under concurrent claims; cancellation reaches a running job within a second.
- **The market-hours hold** (a test clock and fixture `market_sessions` and `exchange_holidays`): nothing is claimed between the open and the close of a trading day; a listed holiday holds nothing; a running run is requeued at the open with `requeues + 1` and no attempt counted, and its partial output is gone; a sweep stopped at the open resumes without rerunning a finished trial.
- **Adjustments:** for an intraday fixture strategy, the metrics of an adjustment equal those of the same filters applied inside the run (the class test that ANA-6 is exact); the slippage percentage reproduces a hand-computed P&L and charges to the paisa for a sell and a buy, under both scopes; the same settings applied twice give one row and one trial; a BTST strategy's day keys are refused.
- **Charges:** a rate row is chosen by the fill's IST date; overlapping rows are refused; each component is exact in nano-paise and the day's rounding follows simulator §6, matching [the reference's worked example](../reference/indian-market-costs-and-contracts.md) (₹62.0251 before rounding) and its rounded day total; `0002_seed_costs.sql` inserts exactly the rows of §2's seed table, all unverified.
- **Trials and hold-outs:** a sweep writes one trial run per combination; a random sweep with a given seed draws the same combinations twice; a trial counts once in its family `(strategy, from, to, mode)`; a run touching a locked hold-out is refused and a second spend is `409`.
- **Registration:** a run waits while the registry does not cover its range; `registry_check` appends in archive order and writes the market table's row for each new day.
- **The risk-free rate:** a day with no row in force gives unknown IV and Greeks; a later row applies from its date; the stale reminder appears after 7 days (the clock injected).
- **Parquet:** every file round-trips through Rust and pyarrow with identical values; a file with an unknown `ssp_schema` is refused; the equity downsampling keeps every fill second and each minute's last second.
- **Atomicity:** a run killed mid-write leaves only `.partial`, which a restart removes; a finished run's directory and row agree.
- **The feed's role:** connected as `ssp_feed`, reading `risk_free_rates` and `market_sessions` succeeds and every other table, and every write, is refused.
- **Isolation:** every repository function requires the caller and filters by its ownership, a share granted to it (reads of a shared run only) or the admin's read-only view (a test lists them and checks each; no write function accepts another owner's row, the admin's included).
- **Trials:** a deleted sweep's or run's trials still count in `family_trial_counts`, and their series are still readable.

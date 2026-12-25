use crate::db::TestDatabase;

const DATA_MODEL: [(&str, &str); 35] = [
    (
        "users",
        concat!(
            "id uuid, username text, email text, role text, password_hash text, ",
            "must_change_password bool, active bool, storage_quota_bytes int8, ",
            "created_at timestamptz, updated_at timestamptz, last_login_at timestamptz",
        ),
    ),
    (
        "sessions",
        concat!(
            "id_hash bytea, user_id uuid, csrf_token text, access_email text, ",
            "created_at timestamptz, last_seen_at timestamptz, expires_at timestamptz, ",
            "revoked_at timestamptz, user_agent text, address inet",
        ),
    ),
    (
        "login_attempts",
        "id int8, username text, address inet, success bool, at timestamptz",
    ),
    (
        "audit_events",
        concat!(
            "id int8, at timestamptz, actor_id uuid, actor_username text, action text, ",
            "target_kind text, target_id text, access_email text, address inet, detail jsonb",
        ),
    ),
    (
        "shares",
        "id uuid, run_id uuid, owner_id uuid, grantee_id uuid, created_at timestamptz",
    ),
    (
        "notifications",
        concat!(
            "id uuid, user_id uuid, kind text, actor_id uuid, actor_username text, ",
            "owner_username text, receiver_username text, subject_kind text, ",
            "subject_id uuid, subject_name text, created_at timestamptz, read_at timestamptz",
        ),
    ),
    (
        "strategies",
        concat!(
            "id uuid, owner_id uuid, name text, description text, latest_version int4, ",
            "archived bool, copied_from_strategy_id uuid, copied_from_version int4, ",
            "created_at timestamptz, updated_at timestamptz, removed_at timestamptz, ",
            "copied_line _uuid",
        ),
    ),
    (
        "strategy_versions",
        concat!(
            "strategy_id uuid, version int4, owner_id uuid, created_at timestamptz, ",
            "created_by uuid, spec jsonb, schema_version int4",
        ),
    ),
    (
        "runs",
        concat!(
            "id uuid, owner_id uuid, strategy_id uuid, strategy_version int4, name text, ",
            "kind text, date_from date, date_to date, data_mode text, bar_timeframe text, ",
            "fill_model text, capital_paise int8, brokerage_plan_id int8, ",
            "include_untrusted_days bool, rate_table_as_of timestamptz, holdout_spent bool, ",
            "cost_table_as_of timestamptz, cost_rows_unverified bool, status text, ",
            "sweep_id uuid, trial_index int4, parameters jsonb, is_oos bool, ",
            "window_index int4, current_adjustment_id uuid, metrics jsonb, days_total int4, ",
            "days_done int4, error text, created_at timestamptz, started_at timestamptz, ",
            "finished_at timestamptz, results_bytes int8, benchmark_sharpe float8, ",
            "fill_delay_seconds int4, special_sessions text, candles jsonb",
        ),
    ),
    (
        "run_adjustments",
        concat!(
            "id uuid, run_id uuid, owner_id uuid, created_by uuid, created_at timestamptz, ",
            "settings jsonb, settings_hash bytea, trial_id uuid, metrics jsonb, analysis_id uuid, ",
            "special_sessions text",
        ),
    ),
    (
        "jobs",
        concat!(
            "id uuid, owner_id uuid, kind text, target jsonb, status text, last_reason text, ",
            "priority int4, claimed_by text, lease_until timestamptz, attempts int4, ",
            "max_attempts int4, requeues int4, progress jsonb, cancel_requested bool, ",
            "error text, created_at timestamptz, started_at timestamptz, finished_at timestamptz",
        ),
    ),
    (
        "sweeps",
        concat!(
            "id uuid, owner_id uuid, strategy_id uuid, strategy_version int4, kind text, ",
            "search text, parameters jsonb, samples int4, seed numeric, split jsonb, ",
            "objective text, run_fields jsonb, trials_total int4, trials_done int4, ",
            "status text, created_at timestamptz, finished_at timestamptz, results_bytes int8, ",
            "special_sessions text",
        ),
    ),
    (
        "trial_ledger",
        concat!(
            "id uuid, owner_id uuid, strategy_id uuid, from_date date, to_date date, ",
            "data_mode text, source text, run_id uuid, sweep_id uuid, trial_index int4, ",
            "adjustment_id uuid, daily_path text, created_at timestamptz",
        ),
    ),
    (
        "family_trial_counts",
        concat!(
            "strategy_id uuid, from_date date, to_date date, data_mode text, owner_id uuid, ",
            "trials_total int8, updated_at timestamptz",
        ),
    ),
    (
        "holdouts",
        concat!(
            "id uuid, owner_id uuid, strategy_id uuid, from_date date, to_date date, ",
            "locked_at timestamptz, spent_at timestamptz, spent_run_id uuid",
        ),
    ),
    (
        "analyses",
        concat!(
            "id uuid, owner_id uuid, subject_kind text, subject_ids _uuid, adjustment_id uuid, ",
            "kind text, automatic bool, parameters jsonb, seed numeric, status text, ",
            "output_path text, summary jsonb, created_at timestamptz, finished_at timestamptz, ",
            "results_bytes int8",
        ),
    ),
    (
        "market_sessions",
        concat!(
            "id int8, exchange text, segment text, open time, close time, ",
            "expiring_index_close time, effective_from date, ",
            "source text, verified bool, verified_by uuid, verified_at timestamptz, note text",
        ),
    ),
    (
        "lot_sizes",
        concat!(
            "id int8, underlying text, instrument_kind text, lot_size int4, first_expiry date, ",
            "source text, verified bool, verified_by uuid, verified_at timestamptz, note text",
        ),
    ),
    (
        "lot_files",
        concat!(
            "id int8, source text, day date, file_name text, file_sha256 text, ",
            "read_at timestamptz, lots int4, error text",
        ),
    ),
    (
        "lot_days",
        concat!(
            "day date, source text, underlying text, instrument_kind text, expiry date, ",
            "lot_size int4, file_name text, file_sha256 text",
        ),
    ),
    (
        "charge_rates",
        concat!(
            "id int8, exchange text, instrument_kind text, component text, side text, ",
            "basis text, rate_ppb int8, applies_to _text, effective_from date, ",
            "source text, verified bool, verified_by uuid, verified_at timestamptz, note text",
        ),
    ),
    (
        "freeze_quantities",
        concat!(
            "id int8, underlying text, instrument_kind text, freeze_qty int8, ",
            "effective_from date, ",
            "source text, verified bool, verified_by uuid, verified_at timestamptz, note text",
        ),
    ),
    (
        "tick_sizes",
        concat!(
            "id int8, underlying text, instrument_kind text, tick_paise int8, ",
            "effective_from date, source text, note text",
        ),
    ),
    (
        "stock_splits",
        concat!(
            "id int8, symbol text, first_day date, new_shares int4, old_shares int4, kind text, ",
            "source text, note text, lots_day date, entered_by uuid, entered_at timestamptz, ",
            "confirmed_by uuid, confirmed_at timestamptz, removed_at timestamptz, event text",
        ),
    ),
    (
        "lot_rises_put_away",
        "id int8, symbol text, day date, put_away_by uuid, put_away_at timestamptz",
    ),
    (
        "brokerage_plans",
        concat!(
            "id int8, name text, instrument_kind text, per_order_paise int8, pct_ppb int8, ",
            "cap_paise int8, effective_from date, ",
            "source text, verified bool, verified_by uuid, verified_at timestamptz, note text",
        ),
    ),
    (
        "risk_free_rates",
        concat!(
            "id int8, effective_from date, rate_ppb int8, entered_by uuid, ",
            "entered_at timestamptz, note text, source text, verified_by uuid, ",
            "verified_at timestamptz, evidence jsonb",
        ),
    ),
    (
        "exchange_holidays",
        concat!(
            "id int8, date date, exchange text, description text, source text, ",
            "entered_by uuid, entered_at timestamptz",
        ),
    ),
    (
        "full_weekend_sessions",
        concat!(
            "id int8, date date, exchange text, description text, source text, ",
            "entered_by uuid, entered_at timestamptz",
        ),
    ),
    (
        "special_sessions",
        concat!(
            "id int8, date date, exchange text, segment text, open time, close time, ",
            "label text, source text, note text, entered_by uuid, entered_at timestamptz",
        ),
    ),
    (
        "market_events",
        concat!(
            "id int8, date date, kind text, description text, source text, ",
            "entered_by uuid, entered_at timestamptz, underlying text",
        ),
    ),
    (
        "market_event_spans",
        concat!(
            "id int8, first_day date, last_day date, source text, entered_by uuid, ",
            "entered_at timestamptz",
        ),
    ),
    (
        "settings",
        "key text, value jsonb, updated_by uuid, updated_at timestamptz",
    ),
    (
        "source_days",
        concat!(
            "date date, source text, kind text, state text, reason text, ",
            "schema_version int4, frames int8, refused_frames int8, duplicates int8, ",
            "axis_untrusted bool, scanned_at timestamptz, holdings jsonb",
        ),
    ),
    (
        "mcp_clients",
        concat!(
            "id uuid, name text, user_id uuid, client_id text, created_by uuid, ",
            "created_at timestamptz, last_used_at timestamptz, last_address inet, ",
            "revoked_at timestamptz, revoked_by uuid",
        ),
    ),
];

#[tokio::test]
async fn every_table_of_the_data_model_exists_with_its_columns_in_order() {
    let (database, pool) = TestDatabase::migrated().await;
    let mut tables: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables
         where table_schema = 'public' and table_type = 'BASE TABLE'
           and table_name <> '_sqlx_migrations'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    tables.sort();
    let mut names: Vec<&str> = DATA_MODEL.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    assert_eq!(tables, names);
    for (table, columns) in DATA_MODEL {
        let found: Vec<(String, String)> = sqlx::query_as(
            "select column_name::text, udt_name::text from information_schema.columns
             where table_schema = 'public' and table_name = $1 order by ordinal_position",
        )
        .bind(table)
        .fetch_all(&pool)
        .await
        .unwrap();
        let found: Vec<String> = found
            .into_iter()
            .map(|(column, udt)| format!("{column} {udt}"))
            .collect();
        assert_eq!(found.join(", "), columns, "{table}");
    }
    database.drop(Some(pool)).await;
}

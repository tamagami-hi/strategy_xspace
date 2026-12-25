insert into users (id, username, email, role, password_hash, must_change_password, active) values
    ('00000000-0000-7000-8000-000000000001', 'owner', 'owner@strategyspace.test', 'user', 'argon2id-hash', false, true),
    ('00000000-0000-7000-8000-000000000002', 'grantee', 'grantee@strategyspace.test', 'user', 'argon2id-hash', false, true);
insert into sessions (id_hash, user_id, csrf_token, access_email, last_seen_at, expires_at) values
    ('\x01', '00000000-0000-7000-8000-000000000001', 'csrf', 'owner@strategyspace.test', now(), now() + interval '1 day');
insert into login_attempts (username, success) values ('owner', true);
insert into audit_events (action) values ('seeded_by_the_test');
insert into strategies (id, owner_id, name, latest_version, archived) values
    ('00000000-0000-7000-8000-000000000010', '00000000-0000-7000-8000-000000000001', 'straddle', 1, false);
insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, schema_version) values
    ('00000000-0000-7000-8000-000000000010', 1, '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000001', '{"legs": []}', 1);
insert into brokerage_plans (name, instrument_kind, effective_from, source, note, per_order_paise) values
    ('flat', 'index_option', '2026-01-01', 'admin', 'the test''s plan', 2000);
insert into exchange_holidays (date, exchange, description, source, entered_by, entered_at) values
    ('2026-12-25', 'NSE', 'Christmas', 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into full_weekend_sessions (date, exchange, description, source, entered_by, entered_at) values
    ('2026-12-26', 'NSE', 'a Saturday session', 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, entered_at) values
    ('TECHM', '2026-11-30', 2, 1, 'bonus', 'NSE', now());
insert into special_sessions (date, exchange, segment, open, close, label, source, entered_by, entered_at) values
    ('2026-11-08', 'NSE', 'fo', '18:00', '19:00', 'Muhurat', 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into market_events (date, kind, description, source, entered_by, entered_at) values
    ('2026-02-01', 'budget', 'the budget', 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into market_event_spans (first_day, last_day, source, entered_by, entered_at) values
    ('2026-05-01', '2026-05-02', 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into risk_free_rates (effective_from, rate_ppb, source, entered_by, entered_at) values
    ('2026-01-01', 55000000, 'admin', '00000000-0000-7000-8000-000000000001', now());
insert into lot_rises_put_away (symbol, day, put_away_by, put_away_at) values
    ('LT', '2026-10-27', '00000000-0000-7000-8000-000000000001', now());
insert into freeze_quantities (underlying, instrument_kind, freeze_qty, effective_from, source, note) values
    ('NIFTY', 'index_option', 1800, '2026-01-01', 'admin', 'the test''s row');
insert into tick_sizes (underlying, instrument_kind, tick_paise, effective_from, source, note) values
    ('NIFTY', 'index_option', 5, '2026-01-01', 'admin', 'the test''s row');
insert into lot_files (source, day, file_name, read_at, lots) values
    ('dhan', '2026-12-01', '2026-12-01.csv.zst', now(), 1);
insert into lot_days (day, source, underlying, instrument_kind, lot_size, file_name, file_sha256) values
    ('2026-12-01', 'dhan', 'RELIANCE', 'equity', 1, '2026-12-01.csv.zst', 'sha');
insert into settings (key, value) values ('seeded_by_the_test', 'true');
insert into mcp_clients (id, name, user_id, client_id, created_by, created_at) values
    ('00000000-0000-7000-8000-000000000009', 'Laptop', '00000000-0000-7000-8000-000000000001',
     'seeded.access', '00000000-0000-7000-8000-000000000001', now());
insert into source_days (date, source, kind, state, scanned_at, frames, duplicates, refused_frames) values
    ('2026-10-28', 'INDICES/NIFTY', 'archive_chain', 'accepted', now(), 1, 0, 0);
insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, parameters, objective,
                    run_fields, trials_total, trials_done, status, results_bytes) values
    ('00000000-0000-7000-8000-000000000030', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010', 1,
     'grid', 'grid', '{}', 'sharpe', '{}', 1, 1, 'done', 100);
insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, date_to, data_mode, fill_model, status, results_bytes) values
    ('00000000-0000-7000-8000-000000000020', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010', 1,
     'every day', '2026-09-01', '2026-10-28', 'per_second', 'next_touch', 'done', 200);
insert into runs (id, owner_id, strategy_id, strategy_version, name, kind, date_from, date_to, data_mode, fill_model, status,
                  sweep_id, trial_index, results_bytes) values
    ('00000000-0000-7000-8000-000000000021', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010', 1,
     'trial 0', 'trial', '2026-09-01', '2026-10-28', 'per_second', 'next_touch', 'done',
     '00000000-0000-7000-8000-000000000030', 0, 50);
insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, source, run_id, daily_path) values
    ('00000000-0000-7000-8000-000000000040', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010',
     '2026-09-01', '2026-10-28', 'per_second', 'run', '00000000-0000-7000-8000-000000000020', 'run.parquet');
insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, source, run_id, adjustment_id, daily_path) values
    ('00000000-0000-7000-8000-000000000041', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010',
     '2026-09-01', '2026-10-28', 'per_second', 'adjustment', '00000000-0000-7000-8000-000000000020',
     '00000000-0000-7000-8000-000000000050', 'adjustment.parquet');
insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, source, sweep_id, trial_index, daily_path) values
    ('00000000-0000-7000-8000-000000000042', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010',
     '2026-09-01', '2026-10-28', 'per_second', 'sweep_trial', '00000000-0000-7000-8000-000000000030', 0, 'trial.parquet');
insert into family_trial_counts (strategy_id, from_date, to_date, data_mode, owner_id, trials_total) values
    ('00000000-0000-7000-8000-000000000010', '2026-09-01', '2026-10-28', 'per_second', '00000000-0000-7000-8000-000000000001', 3);
insert into run_adjustments (id, run_id, owner_id, created_by, settings, settings_hash, trial_id, metrics) values
    ('00000000-0000-7000-8000-000000000050', '00000000-0000-7000-8000-000000000020', '00000000-0000-7000-8000-000000000001',
     '00000000-0000-7000-8000-000000000001', '{"slippage_pct_ppb": 5000000}', '\x01', '00000000-0000-7000-8000-000000000041', '{}');
insert into shares (id, run_id, owner_id, grantee_id) values
    ('00000000-0000-7000-8000-000000000060', '00000000-0000-7000-8000-000000000020', '00000000-0000-7000-8000-000000000001',
     '00000000-0000-7000-8000-000000000002');
insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at, spent_at, spent_run_id) values
    ('00000000-0000-7000-8000-000000000070', '00000000-0000-7000-8000-000000000001', '00000000-0000-7000-8000-000000000010',
     '2026-11-01', '2026-11-30', now(), now(), '00000000-0000-7000-8000-000000000020');
insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, parameters, seed, status, output_path, results_bytes) values
    ('00000000-0000-7000-8000-000000000080', '00000000-0000-7000-8000-000000000001', 'run',
     '{00000000-0000-7000-8000-000000000020}', 'permutation', false, '{}', 7, 'done', 'analyses/a', 300);
insert into notifications (id, user_id, kind, actor_id, actor_username, owner_username, receiver_username, subject_kind,
                           subject_id, subject_name, created_at) values
    ('00000000-0000-7000-8000-000000000090', '00000000-0000-7000-8000-000000000002', 'run_shared',
     '00000000-0000-7000-8000-000000000001', 'owner', 'owner', 'grantee', 'run', '00000000-0000-7000-8000-000000000020', 'every day', now()),
    ('00000000-0000-7000-8000-000000000091', '00000000-0000-7000-8000-000000000002', 'share_stopped',
     '00000000-0000-7000-8000-000000000001', 'owner', 'owner', 'grantee', 'run', '00000000-0000-7000-8000-000000000020', 'every day', now()),
    ('00000000-0000-7000-8000-000000000092', '00000000-0000-7000-8000-000000000002', 'strategy_copied',
     '00000000-0000-7000-8000-000000000001', 'owner', 'owner', 'grantee', 'strategy', '00000000-0000-7000-8000-000000000010', 'straddle', now());
insert into jobs (id, owner_id, kind, target, status)
select gen_random_uuid(), '00000000-0000-7000-8000-000000000001', kind, '{}', status
from unnest(array['builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'registry_check',
                  'transcode', 'market_scan', 'lot_refresh', 'rate_import']) as kind,
     unnest(array['queued', 'claimed', 'running', 'done']) as status;

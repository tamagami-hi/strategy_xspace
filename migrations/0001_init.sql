create table users (
    id uuid primary key,
    username text not null unique check (username = lower(username)),
    email text not null unique check (email = lower(email)),
    role text not null check (role in ('admin', 'user')),
    password_hash text not null,
    must_change_password bool not null,
    active bool not null,
    storage_quota_bytes bigint null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    last_login_at timestamptz null
);

create table sessions (
    id_hash bytea primary key,
    user_id uuid not null references users (id),
    csrf_token text not null,
    access_email text not null,
    created_at timestamptz not null default now(),
    last_seen_at timestamptz not null,
    expires_at timestamptz not null,
    revoked_at timestamptz null,
    user_agent text null,
    address inet null
);
create index sessions_live_by_user on sessions (user_id) where revoked_at is null;

create table login_attempts (
    id bigserial primary key,
    username text not null,
    address inet null,
    success bool not null,
    at timestamptz not null default now()
);
create index login_attempts_by_username on login_attempts (username, at);
create index login_attempts_by_address on login_attempts (address, at);

create table audit_events (
    id bigserial primary key,
    at timestamptz not null default now(),
    actor_id uuid null references users (id),
    actor_username text null,
    action text not null,
    target_kind text null,
    target_id text null,
    access_email text null,
    address inet null,
    detail jsonb null
);

create table strategies (
    id uuid primary key,
    owner_id uuid not null references users (id),
    name text not null,
    description text null,
    latest_version int not null,
    archived bool not null,
    copied_from_strategy_id uuid null,
    copied_from_version int null,
    created_at timestamptz not null default now(),
    updated_at timestamptz not null default now(),
    unique (owner_id, name)
);
create index strategies_by_owner on strategies (owner_id, created_at desc);

create table strategy_versions (
    strategy_id uuid not null references strategies (id),
    version int not null,
    owner_id uuid not null references users (id),
    created_at timestamptz not null default now(),
    created_by uuid not null references users (id),
    spec jsonb not null,
    schema_version int not null,
    primary key (strategy_id, version)
);
create index strategy_versions_by_owner on strategy_versions (owner_id, created_at desc);

create function strategy_versions_refuse_update() returns trigger
language plpgsql as $$
begin
    raise exception 'strategy_versions rows are immutable: a new version is a new row';
end
$$;
create trigger strategy_versions_immutable
    before update on strategy_versions
    for each row execute function strategy_versions_refuse_update();

create table brokerage_plans (
    id bigserial primary key,
    name text not null,
    instrument_kind text not null,
    per_order_paise bigint null,
    pct_ppb bigint null,
    cap_paise bigint null,
    effective_from date not null,
    source text not null,
    verified bool not null default false,
    verified_by uuid null references users (id),
    verified_at timestamptz null,
    note text not null,
    unique (name, instrument_kind, effective_from),
    check (per_order_paise is not null or pct_ppb is not null)
);

create table sweeps (
    id uuid primary key,
    owner_id uuid not null references users (id),
    strategy_id uuid not null,
    strategy_version int not null,
    kind text not null check (kind in ('grid', 'random', 'walk_forward')),
    search text not null check (search in ('grid', 'random')),
    parameters jsonb not null,
    samples int null,
    seed numeric(20, 0) null,
    split jsonb null,
    objective text not null,
    run_fields jsonb not null,
    trials_total int not null,
    trials_done int not null,
    status text not null,
    created_at timestamptz not null default now(),
    finished_at timestamptz null,
    foreign key (strategy_id, strategy_version) references strategy_versions (strategy_id, version)
);
create index sweeps_by_owner on sweeps (owner_id, created_at desc);

create table runs (
    id uuid primary key,
    owner_id uuid not null references users (id),
    strategy_id uuid not null,
    strategy_version int not null,
    name text not null,
    kind text not null default 'run' check (kind in ('run', 'trial')),
    date_from date not null,
    date_to date not null,
    data_mode text not null check (data_mode in ('per_second', 'ohlc', 'hybrid')),
    bar_timeframe text null
        check (bar_timeframe in ('1m', '3m', '5m', '10m', '15m', '30m', '60m', '1d')),
    fill_model text not null
        check (fill_model in ('next_touch', 'same_touch', 'ltp', 'next_bar_open')),
    capital_paise bigint null,
    brokerage_plan_id bigint null references brokerage_plans (id),
    include_untrusted_days bool not null default false,
    rate_table_as_of timestamptz null,
    holdout_spent bool not null default false,
    cost_table_as_of timestamptz null,
    cost_rows_unverified bool null,
    status text not null check (status in ('queued', 'running', 'done', 'failed', 'cancelled')),
    sweep_id uuid null references sweeps (id) on delete cascade,
    trial_index int null,
    parameters jsonb null,
    is_oos bool null,
    window_index int null,
    current_adjustment_id uuid null,
    metrics jsonb null,
    days_total int null,
    days_done int null,
    error text null,
    created_at timestamptz not null default now(),
    started_at timestamptz null,
    finished_at timestamptz null,
    results_bytes bigint null,
    foreign key (strategy_id, strategy_version) references strategy_versions (strategy_id, version)
);
create index runs_by_owner on runs (owner_id, created_at desc);
create index runs_by_owner_status on runs (owner_id, status);
create index runs_by_sweep on runs (sweep_id);

create table trial_ledger (
    id uuid primary key,
    owner_id uuid not null references users (id),
    strategy_id uuid not null references strategies (id),
    from_date date not null,
    to_date date not null,
    data_mode text not null,
    source text not null check (source in ('run', 'sweep_trial', 'adjustment')),
    run_id uuid null,
    sweep_id uuid null,
    trial_index int null,
    adjustment_id uuid null,
    daily_path text not null,
    created_at timestamptz not null default now()
);
create index trial_ledger_by_family
    on trial_ledger (strategy_id, from_date, to_date, data_mode, created_at);
create index trial_ledger_by_owner on trial_ledger (owner_id, created_at desc);

create table run_adjustments (
    id uuid primary key,
    run_id uuid not null references runs (id) on delete cascade,
    owner_id uuid not null references users (id),
    created_by uuid not null references users (id),
    created_at timestamptz not null default now(),
    settings jsonb not null,
    settings_hash bytea not null,
    trial_id uuid not null references trial_ledger (id),
    metrics jsonb not null,
    analysis_id uuid null,
    unique (run_id, settings_hash)
);
create index run_adjustments_by_owner on run_adjustments (owner_id, created_at desc);

create function run_adjustments_refuse_update() returns trigger
language plpgsql as $$
begin
    if (to_jsonb(new) - 'analysis_id') is distinct from (to_jsonb(old) - 'analysis_id') then
        raise exception 'run_adjustments rows are immutable but for analysis_id';
    end if;
    return new;
end
$$;
create trigger run_adjustments_immutable
    before update on run_adjustments
    for each row execute function run_adjustments_refuse_update();

create table shares (
    id uuid primary key,
    run_id uuid not null references runs (id) on delete cascade,
    owner_id uuid not null references users (id),
    grantee_id uuid not null references users (id),
    created_at timestamptz not null default now(),
    unique (run_id, grantee_id)
);
create index shares_by_grantee on shares (grantee_id, created_at desc);
create index shares_by_owner on shares (owner_id, created_at desc);

create table jobs (
    id uuid primary key,
    owner_id uuid null references users (id),
    kind text not null check (kind in (
        'builder_run', 'sweep', 'walk_forward', 'analysis', 'transcode', 'registry_check'
    )),
    target jsonb not null,
    status text not null
        check (status in ('queued', 'claimed', 'running', 'done', 'failed', 'cancelled')),
    last_reason text null,
    priority int not null default 0,
    claimed_by text null,
    lease_until timestamptz null,
    attempts int not null default 0,
    max_attempts int not null default 3,
    requeues int not null default 0,
    progress jsonb null,
    cancel_requested bool not null default false,
    error text null,
    created_at timestamptz not null default now(),
    started_at timestamptz null,
    finished_at timestamptz null
);
create index jobs_claim on jobs (status, kind, priority desc, created_at);
create index jobs_by_owner_status on jobs (owner_id, status);
create index jobs_by_owner on jobs (owner_id, created_at desc);

create table family_trial_counts (
    strategy_id uuid not null references strategies (id),
    from_date date not null,
    to_date date not null,
    data_mode text not null,
    owner_id uuid not null references users (id),
    trials_total bigint not null,
    updated_at timestamptz not null default now(),
    primary key (strategy_id, from_date, to_date, data_mode)
);

create table holdouts (
    id uuid primary key,
    owner_id uuid not null references users (id),
    strategy_id uuid not null references strategies (id),
    from_date date not null,
    to_date date not null,
    locked_at timestamptz not null,
    spent_at timestamptz null,
    spent_run_id uuid null references runs (id)
);
create unique index holdouts_one_unspent_per_strategy on holdouts (strategy_id)
    where spent_at is null;

create table analyses (
    id uuid primary key,
    owner_id uuid not null references users (id),
    subject_kind text not null check (subject_kind in ('run', 'sweep', 'compare')),
    subject_ids uuid[] not null,
    adjustment_id uuid null,
    kind text not null,
    automatic bool not null,
    parameters jsonb not null,
    seed numeric(20, 0) not null,
    status text not null,
    output_path text not null,
    summary jsonb null,
    created_at timestamptz not null default now(),
    finished_at timestamptz null
);
create index analyses_by_owner on analyses (owner_id, created_at desc);

create table market_sessions (
    id bigserial primary key,
    exchange text not null check (exchange in ('NSE', 'BSE')),
    segment text not null check (segment in ('fo', 'cm')),
    open time not null,
    close time not null,
    expiring_index_close time null,
    effective_from date not null,
    source text not null,
    verified bool not null default false,
    verified_by uuid null references users (id),
    verified_at timestamptz null,
    note text not null,
    unique (exchange, segment, effective_from)
);

create table lot_sizes (
    id bigserial primary key,
    underlying text not null,
    instrument_kind text not null
        check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'equity')),
    lot_size int not null,
    first_expiry date not null,
    source text not null,
    verified bool not null default false,
    verified_by uuid null references users (id),
    verified_at timestamptz null,
    note text not null,
    unique (underlying, instrument_kind, first_expiry)
);

create table charge_rates (
    id bigserial primary key,
    exchange text not null check (exchange in ('NSE', 'BSE')),
    instrument_kind text not null check (instrument_kind in (
        'index_option', 'index_future', 'stock_future', 'equity_intraday', 'equity_delivery'
    )),
    component text not null check (component in (
        'stt', 'stt_on_exercise', 'exchange_txn', 'sebi_fee', 'stamp_duty', 'ipft', 'clearing', 'gst'
    )),
    side text not null check (side in ('buy', 'sell', 'both')),
    basis text not null
        check (basis in ('premium_turnover', 'turnover', 'settlement_value', 'charges')),
    rate_ppb bigint not null,
    applies_to text[] null,
    effective_from date not null,
    source text not null,
    verified bool not null default false,
    verified_by uuid null references users (id),
    verified_at timestamptz null,
    note text not null,
    unique (exchange, instrument_kind, component, side, effective_from)
);

create table risk_free_rates (
    id bigserial primary key,
    effective_from date not null unique,
    rate_ppb bigint not null,
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    note text null
);

create table exchange_holidays (
    id bigserial primary key,
    date date not null,
    exchange text not null check (exchange in ('NSE', 'BSE')),
    description text not null,
    source text not null,
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    unique (date, exchange)
);

create table market_events (
    id bigserial primary key,
    date date not null,
    kind text not null check (kind in ('budget', 'policy', 'election', 'results', 'other')),
    description text not null,
    source text not null,
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    unique (date, kind, description)
);

create table settings (
    key text primary key,
    value jsonb not null,
    updated_by uuid null references users (id),
    updated_at timestamptz not null default now()
);

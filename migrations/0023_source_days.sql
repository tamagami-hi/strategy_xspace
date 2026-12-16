create table source_days (
    date date not null,
    source text not null,
    kind text not null check (kind in ('archive_chain', 'archive_matrix', 'candle')),
    state text not null check (state in ('accepted', 'refused', 'left_out')),
    reason text null,
    schema_version integer null,
    frames bigint null check (frames >= 0),
    refused_frames bigint null check (refused_frames >= 0),
    duplicates bigint null check (duplicates >= 0),
    axis_untrusted boolean null,
    scanned_at timestamptz not null,
    holdings jsonb null check (holdings is null or jsonb_typeof(holdings) = 'array'),
    primary key (date, source),
    check ((state = 'accepted') = (reason is null)),
    check (holdings is null or kind <> 'archive_chain')
);
create index source_days_kind_state on source_days (kind, state, date);
create index source_days_holdings on source_days using gin (holdings jsonb_path_ops);

alter table jobs drop constraint jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in (
    'builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'transcode',
    'registry_check', 'lot_refresh', 'rate_import', 'market_scan'
));

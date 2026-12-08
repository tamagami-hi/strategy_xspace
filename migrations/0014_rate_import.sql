alter table risk_free_rates
    add column source text not null default 'admin' check (source in ('admin', 'rbi_import')),
    add column verified_by uuid null references users (id),
    add column verified_at timestamptz null,
    add column evidence jsonb null,
    alter column entered_by drop not null,
    add constraint risk_free_rates_entered_by_its_source
        check ((source = 'admin') = (entered_by is not null));

alter table jobs drop constraint jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in (
    'builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'transcode',
    'registry_check', 'lot_refresh', 'rate_import'
));

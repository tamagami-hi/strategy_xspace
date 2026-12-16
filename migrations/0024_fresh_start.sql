insert into audit_events (action, target_kind, detail)
select 'fresh_start', 'database', counted.counts
from (select jsonb_build_object(
    'runs', (select count(*) from runs),
    'sweeps', (select count(*) from sweeps),
    'run_adjustments', (select count(*) from run_adjustments),
    'shares', (select count(*) from shares),
    'holdouts', (select count(*) from holdouts),
    'analyses', (select count(*) from analyses),
    'notifications', (select count(*) from notifications where subject_kind = 'run'),
    'jobs', (select count(*) from jobs where kind in
        ('builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'registry_check'))
) as counts) as counted
where exists (select 1 from jsonb_each(counted.counts) where (value)::bigint > 0);

delete from notifications where subject_kind = 'run';
delete from shares;
delete from run_adjustments;
delete from holdouts;
delete from runs;
delete from sweeps;
delete from analyses;
delete from jobs where kind in
    ('builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'registry_check');

alter table jobs drop constraint if exists jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in (
    'builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'transcode',
    'market_scan', 'lot_refresh', 'rate_import'
));

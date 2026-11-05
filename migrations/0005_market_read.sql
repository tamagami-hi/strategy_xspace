alter table jobs drop constraint jobs_kind_check;
alter table jobs add constraint jobs_kind_check check (kind in (
    'builder_run', 'sweep', 'walk_forward', 'analysis', 'market_read', 'transcode',
    'registry_check', 'lot_refresh'
));

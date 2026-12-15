-- Every live user a row names becomes the test admin, so a row keeps whether
-- it was verified and who entered it is someone the test database knows.
-- The live rows replace the migrations' seeds whole; the test's own job
-- limits stay (ssp-test-profile writes them by the clock, DEP-17), the replay
-- store's budget is not copied (the test has no store), and the market-hours
-- hold is off, so the test runs its market-hours profile in the session.
do $$
declare
    test_admin uuid := (select id from public.users where role = 'admin' order by created_at limit 1);
begin
    if test_admin is null then
        raise exception 'the test admin does not exist yet';
    end if;
    update ssp_import.brokerage_plans set verified_by = test_admin where verified_by is not null;
    update ssp_import.charge_rates set verified_by = test_admin where verified_by is not null;
    update ssp_import.market_sessions set verified_by = test_admin where verified_by is not null;
    update ssp_import.lot_sizes set verified_by = test_admin where verified_by is not null;
    update ssp_import.exchange_holidays set entered_by = test_admin;
    update ssp_import.risk_free_rates set entered_by = test_admin;
    update ssp_import.market_events set entered_by = test_admin;
    update ssp_import.market_event_spans set entered_by = test_admin;
    update ssp_import.full_weekend_sessions set entered_by = test_admin;
    update ssp_import.settings set updated_by = test_admin where updated_by is not null;
    delete from ssp_import.settings where key in (
        'max_jobs_per_user', 'max_builder_jobs', 'max_analysis_jobs', 'max_replays_per_user',
        'cache_budget_gib', 'market_hours_hold'
    );
    insert into ssp_import.settings (key, value, updated_by, updated_at)
        values ('market_hours_hold', 'false'::jsonb, test_admin, now());
end
$$;

delete from public.brokerage_plans;
delete from public.charge_rates;
delete from public.market_sessions;
delete from public.lot_sizes;
delete from public.exchange_holidays;
delete from public.risk_free_rates;
delete from public.market_events;

insert into public.brokerage_plans select * from ssp_import.brokerage_plans;
do $$
begin
    if exists (select 1 from pg_catalog.pg_trigger where tgname = 'charge_rates_one_in_force') then
        alter table public.charge_rates disable trigger charge_rates_one_in_force;
    end if;
end
$$;
insert into public.charge_rates select * from ssp_import.charge_rates;
do $$
begin
    if exists (select 1 from pg_catalog.pg_trigger where tgname = 'charge_rates_one_in_force') then
        alter table public.charge_rates enable trigger charge_rates_one_in_force;
    end if;
end
$$;
insert into public.market_sessions select * from ssp_import.market_sessions;
insert into public.lot_sizes select * from ssp_import.lot_sizes;
insert into public.exchange_holidays select * from ssp_import.exchange_holidays;
insert into public.risk_free_rates select * from ssp_import.risk_free_rates;
insert into public.market_events select * from ssp_import.market_events;
insert into public.settings select * from ssp_import.settings
    on conflict (key) do update
    set value = excluded.value, updated_by = excluded.updated_by, updated_at = excluded.updated_at;

do $$
declare
    admin_table text;
begin
    foreach admin_table in array array[
        'brokerage_plans', 'charge_rates', 'market_sessions', 'lot_sizes',
        'exchange_holidays', 'risk_free_rates', 'market_events'
    ] loop
        execute format(
            'select pg_catalog.setval(pg_catalog.pg_get_serial_sequence(%L, ''id''), coalesce(max(id), 0) + 1, false) from public.%I',
            'public.' || admin_table, admin_table
        );
    end loop;
end
$$;

do $$
begin
    if exists (select 1 from ssp_import.held where name = 'market_event_spans') then
        delete from public.market_event_spans;
        insert into public.market_event_spans select * from ssp_import.market_event_spans;
        perform pg_catalog.setval(pg_catalog.pg_get_serial_sequence('public.market_event_spans', 'id'),
            coalesce((select max(id) from public.market_event_spans), 0) + 1, false);
    end if;
end
$$;

do $$
begin
    if exists (select 1 from ssp_import.held where name = 'full_weekend_sessions') then
        delete from public.full_weekend_sessions;
        insert into public.full_weekend_sessions select * from ssp_import.full_weekend_sessions;
        perform pg_catalog.setval(pg_catalog.pg_get_serial_sequence('public.full_weekend_sessions', 'id'),
            coalesce((select max(id) from public.full_weekend_sessions), 0) + 1, false);
    end if;
end
$$;

drop schema ssp_import cascade;

select 'copied', t.name, t.rows from (
    select 'brokerage_plans' as name, count(*) as rows from public.brokerage_plans
    union all select 'charge_rates', count(*) from public.charge_rates
    union all select 'market_sessions', count(*) from public.market_sessions
    union all select 'lot_sizes', count(*) from public.lot_sizes
    union all select 'exchange_holidays', count(*) from public.exchange_holidays
    union all select 'risk_free_rates', count(*) from public.risk_free_rates
    union all select 'market_events', count(*) from public.market_events
    union all select 'market_event_spans', count(*) from public.market_event_spans
    union all select 'full_weekend_sessions', count(*) from public.full_weekend_sessions
    union all select 'settings', count(*) from public.settings
) as t;

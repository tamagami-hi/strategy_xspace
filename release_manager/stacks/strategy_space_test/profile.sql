-- The test stack's job limits by the clock (DEP-17), run every minute by
-- ssp-test-profile. :now is the moment judged: now() in the container, a fixed
-- time in tests/release/test_stack_profile.sh. A day is a trading day as the
-- app's calendar says (ssp_core::calendar::market::market_at): NSE or BSE holds
-- a session, a special F&O session that day or a weekday not in its holidays.
-- Market hours are 09:00 to 16:00 IST on a trading day, and a special session
-- from 15 minutes before it opens to 30 minutes after it closes: 2 builder, 2
-- per-user and 2 analysis jobs. Every other moment, weekends and holidays
-- included, takes the after-hours limits: 4, 4 and 1. A row is written only
-- when its value changes, and each change is printed.
with clock as (
    select (:now)::timestamptz at time zone 'Asia/Kolkata' as ist
), today as (
    select ist::date as d, ist::time as t from clock
), regular as (
    select bool_or(
        extract(isodow from today.d) < 6
        and not exists (
            select 1 from exchange_holidays h
            where h.exchange = x.exchange and h.date = today.d
        )
    ) as trading
    from (values ('NSE'), ('BSE')) as x (exchange), today
), market as (
    select (regular.trading and today.t >= time '09:00' and today.t < time '16:00')
        or exists (
            select 1 from special_sessions s
            where s.segment = 'fo' and s.date = today.d
              and today.t >= s.open - interval '15 minutes'
              and today.t < s.close + interval '30 minutes'
        ) as open
    from regular, today
), wanted as (
    select w.key, w.value::jsonb as value
    from market, lateral (values
        ('max_builder_jobs', case when market.open then '2' else '4' end),
        ('max_jobs_per_user', case when market.open then '2' else '4' end),
        ('max_analysis_jobs', case when market.open then '2' else '1' end)
    ) as w (key, value)
)
insert into settings (key, value, updated_at)
select key, value, now() from wanted
on conflict (key) do update
    set value = excluded.value, updated_by = null, updated_at = excluded.updated_at
    where settings.value is distinct from excluded.value
returning 'profile: ' || key || ' = ' || value::text;

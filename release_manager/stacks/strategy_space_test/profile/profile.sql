-- The test stack's job settings by the clock (DEP-17, DEP-20), run every minute
-- by ssp-test-profile. :now is the moment judged: now() in the container, a
-- fixed time in tests/release/test_stack_profile.sh. A day is a trading day as
-- the app's calendar says (ssp_core::calendar::market::market_at): NSE or BSE
-- holds a session, a special F&O session that day or a weekday not in its
-- holidays. Market hours are 09:00 to 16:00 IST on a trading day, and a
-- special session from 15 minutes before it opens to 30 minutes after it closes.
--
-- In market hours job_room is false and the counts hold: 2 builder, 2 per-user
-- and 2 analysis jobs. Every other moment, weekends and holidays included,
-- job_room is true: a builder job starts whenever the test app has room for it,
-- judged by ssp-app at each claim (DEP-20), and the builder and per-user counts
-- are not read; analyses keep their count of 2, the worker's own 5 GiB over the
-- 2 GiB an analysis may take. The live stack has no job_room row, so its claim
-- never judges room.
--
-- builder_job_memory_mib is the budget each builder job is held to: 1024,
-- measured on this stack on 2026-12-19 (1.4.1, mimalloc), where a whole candle
-- sweep on 6 threads peaked at 688 MiB and a per-second one on 5 at 540. While
-- it is null and job_room is true no builder job starts (rule 7).
--
-- A row is written only when its value changes, and each change is printed.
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
        ('job_room', case when market.open then 'false' else 'true' end),
        ('builder_job_memory_mib', '1024'),
        ('max_builder_jobs', '2'),
        ('max_jobs_per_user', '2'),
        ('max_analysis_jobs', '2')
    ) as w (key, value)
)
insert into settings (key, value, updated_at)
select key, value, now() from wanted
on conflict (key) do update
    set value = excluded.value, updated_by = null, updated_at = excluded.updated_at
    where settings.value is distinct from excluded.value
returning 'profile: ' || key || ' = ' || value::text;

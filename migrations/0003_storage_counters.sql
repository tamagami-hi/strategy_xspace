alter table sweeps add column results_bytes bigint null check (results_bytes >= 0);
alter table analyses add column results_bytes bigint null check (results_bytes >= 0);

create view user_storage as
select u.id as owner_id,
    coalesce((select sum(r.results_bytes) from runs r
              where r.owner_id = u.id and r.results_bytes >= 0), 0)
    + coalesce((select sum(s.results_bytes) from sweeps s where s.owner_id = u.id), 0)
    + coalesce((select sum(a.results_bytes) from analyses a where a.owner_id = u.id), 0)
        as storage_bytes,
    not exists (select 1 from runs r where r.owner_id = u.id
                and (r.results_bytes < 0 or (r.status = 'done' and r.results_bytes is null)))
    and not exists (select 1 from sweeps s where s.owner_id = u.id
                    and s.status in ('done', 'failed', 'cancelled') and s.results_bytes is null)
    and not exists (select 1 from analyses a where a.owner_id = u.id
                    and a.status in ('done', 'failed', 'cancelled') and a.results_bytes is null)
        as storage_known
from users u;

alter table strategies add column copied_line uuid[] not null default '{}';

with recursive line as (
    select id, copied_from_strategy_id as source, 1 as distance
    from strategies
    where copied_from_strategy_id is not null
    union all
    select line.id, above.copied_from_strategy_id, line.distance + 1
    from line
    join strategies above on above.id = line.source
    where above.copied_from_strategy_id is not null
)
update strategies
set copied_line = told.sources
from (select id, array_agg(source order by distance) as sources from line group by id) told
where strategies.id = told.id;

create function strategies_keep_copied_line() returns trigger
language plpgsql as $$
begin
    new.copied_line := array_remove(array[new.copied_from_strategy_id], null) || coalesce(
        (select above.copied_line from public.strategies above
         where above.id = new.copied_from_strategy_id),
        '{}'
    );
    return new;
end
$$;

create trigger strategies_copied_line
    before insert on strategies
    for each row execute function strategies_keep_copied_line();

create or replace function holdouts_refuse_spent_dates() returns trigger
language plpgsql as $$
declare
    family uuid[];
begin
    select array_prepend(id, copied_line) into family
    from public.strategies where id = new.strategy_id for no key update;
    perform 1 from public.holdouts where strategy_id = any(family) order by id for update;
    if exists (
        select 1 from public.holdouts spent
        where spent.strategy_id = any(family)
          and spent.spent_at is not null
          and spent.from_date <= new.to_date
          and spent.to_date >= new.from_date
    ) then
        raise exception using
            errcode = 'exclusion_violation',
            constraint = 'holdouts_dates_spent_once',
            message = 'these dates overlap a spent hold-out of the strategy or of one it was copied from';
    end if;
    return new;
end
$$;

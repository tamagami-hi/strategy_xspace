create function strategies_spent_with(asked uuid) returns uuid[]
language sql stable as $$
    select array_prepend(one.id, one.copied_line) || array(
        select other.id
        from public.strategies other
        where other.owner_id = one.owner_id
          and other.copied_line && array_prepend(one.id, one.copied_line)
    )
    from public.strategies one
    where one.id = asked
$$;

create or replace function holdouts_refuse_spent_dates() returns trigger
language plpgsql as $$
declare
    family uuid[];
begin
    perform 1 from public.strategies where id = new.strategy_id for no key update;
    family := public.strategies_spent_with(new.strategy_id);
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
            message = 'these dates overlap a spent hold-out of the strategy or of its family of copies';
    end if;
    return new;
end
$$;

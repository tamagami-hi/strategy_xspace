create function holdouts_refuse_spent_dates() returns trigger
language plpgsql as $$
begin
    perform 1 from public.strategies where id = new.strategy_id for no key update;
    perform 1 from public.holdouts where strategy_id = new.strategy_id for update;
    if exists (
        select 1 from public.holdouts spent
        where spent.strategy_id = new.strategy_id
          and spent.spent_at is not null
          and spent.from_date <= new.to_date
          and spent.to_date >= new.from_date
    ) then
        raise exception using
            errcode = 'exclusion_violation',
            constraint = 'holdouts_dates_spent_once',
            message = 'these dates overlap a spent hold-out of the strategy';
    end if;
    return new;
end
$$;

create trigger holdouts_dates_spent_once
    before insert on holdouts
    for each row execute function holdouts_refuse_spent_dates();

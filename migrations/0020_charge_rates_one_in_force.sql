create function charge_rates_basis_group(basis text) returns text
language sql immutable as $$
    select case when basis in ('premium_turnover', 'turnover') then 'trade' else basis end
$$;

create function charge_rates_refuse_a_second_in_force() returns trigger
language plpgsql as $$
begin
    perform pg_advisory_xact_lock(hashtext('charge_rates_one_in_force'));
    if exists (
        select 1 from public.charge_rates other
        where other.id <> new.id
          and other.exchange = new.exchange
          and other.instrument_kind = new.instrument_kind
          and other.component = new.component
          and other.effective_from = new.effective_from
          and (other.side = new.side or other.side = 'both' or new.side = 'both')
          and public.charge_rates_basis_group(other.basis) = public.charge_rates_basis_group(new.basis)
    ) then
        raise exception using
            errcode = 'unique_violation',
            message = 'a charge row already applies to the same fills from this date';
    end if;
    return new;
end
$$;

create trigger charge_rates_one_in_force
    before insert or update on charge_rates
    for each row execute function charge_rates_refuse_a_second_in_force();

alter table runs drop constraint runs_check;
alter table runs add constraint runs_candles_check
    check (candles is null or (data_mode in ('ohlc', 'hybrid') and jsonb_typeof(candles) = 'object'));

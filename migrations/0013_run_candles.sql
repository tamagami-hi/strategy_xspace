alter table runs add column candles jsonb
    check (candles is null or (data_mode = 'ohlc' and jsonb_typeof(candles) = 'object'));

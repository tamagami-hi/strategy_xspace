alter table market_events add column underlying text null;
alter table market_events drop constraint market_events_date_kind_description_key;
alter table market_events add constraint market_events_date_kind_description_underlying_key
    unique nulls not distinct (date, kind, description, underlying);

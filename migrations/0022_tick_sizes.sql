create table tick_sizes (
    id bigserial primary key,
    underlying text not null,
    instrument_kind text not null
        check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'stock_option')),
    tick_paise bigint not null check (tick_paise >= 1),
    effective_from date not null,
    source text not null,
    note text not null,
    unique (underlying, instrument_kind, effective_from)
);

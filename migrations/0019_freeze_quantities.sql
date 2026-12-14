create table freeze_quantities (
    id bigserial primary key,
    underlying text not null,
    instrument_kind text not null
        check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'stock_option')),
    freeze_qty bigint not null check (freeze_qty >= 1),
    effective_from date not null,
    source text not null,
    verified bool not null default false,
    verified_by uuid null references users (id),
    verified_at timestamptz null,
    note text not null,
    unique (underlying, instrument_kind, effective_from)
);

create table lot_files (
    id bigserial primary key,
    source text not null check (source in ('nse', 'dhan')),
    day date not null,
    file_name text not null,
    file_sha256 text null,
    read_at timestamptz not null,
    lots int not null check (lots >= 0),
    error text null,
    unique (source, day)
);

create table lot_days (
    day date not null,
    source text not null check (source in ('nse', 'dhan')),
    underlying text not null,
    instrument_kind text not null
        check (instrument_kind in ('index_option', 'index_future', 'stock_future', 'equity')),
    expiry date null,
    lot_size int not null check (lot_size >= 1),
    file_name text not null,
    file_sha256 text not null,
    check ((instrument_kind = 'equity') = (expiry is null)),
    unique nulls not distinct (day, source, underlying, instrument_kind, expiry)
);
create index lot_days_by_contract on lot_days (underlying, instrument_kind, expiry, day desc);

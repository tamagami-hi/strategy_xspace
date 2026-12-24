create table stock_splits (
    id bigserial primary key,
    symbol text not null check (symbol <> ''),
    first_day date not null,
    new_shares integer not null check (new_shares > 0),
    old_shares integer not null check (old_shares > 0),
    kind text not null check (kind in ('split', 'bonus')),
    source text not null,
    note text not null default '',
    entered_by uuid references users (id),
    entered_at timestamptz not null,
    confirmed_by uuid references users (id),
    confirmed_at timestamptz,
    removed_at timestamptz,
    unique (symbol, first_day),
    check (new_shares <> old_shares),
    check ((confirmed_by is null) = (confirmed_at is null))
);

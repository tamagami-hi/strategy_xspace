create table stock_splits (
    id bigserial primary key,
    symbol text not null check (symbol <> ''),
    first_day date not null,
    new_shares integer not null check (new_shares > 0),
    old_shares integer not null check (old_shares > 0),
    kind text check (kind in ('split', 'bonus')),
    source text not null,
    note text not null default '',
    lots_day date,
    entered_by uuid references users (id),
    entered_at timestamptz not null,
    confirmed_by uuid references users (id),
    confirmed_at timestamptz,
    removed_at timestamptz,
    check (new_shares <> old_shares),
    check ((confirmed_by is null) = (confirmed_at is null)),
    check (confirmed_at is null or kind is not null)
);
create unique index stock_splits_in_force on stock_splits (symbol, first_day)
    where removed_at is null;

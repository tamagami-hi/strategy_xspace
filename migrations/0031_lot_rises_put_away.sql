create table lot_rises_put_away (
    id bigserial primary key,
    symbol text not null check (symbol <> ''),
    day date not null,
    put_away_by uuid not null references users (id),
    put_away_at timestamptz not null,
    unique (symbol, day)
);

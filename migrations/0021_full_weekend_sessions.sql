create table full_weekend_sessions (
    id bigserial primary key,
    date date not null check (extract(isodow from date) in (6, 7)),
    exchange text not null check (exchange in ('NSE', 'BSE')),
    description text not null,
    source text not null,
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    unique (date, exchange)
);

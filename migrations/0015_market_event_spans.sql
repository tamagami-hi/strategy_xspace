create table market_event_spans (
    id bigserial primary key,
    first_day date not null,
    last_day date not null,
    source text not null,
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    check (first_day <= last_day),
    unique (first_day, last_day)
);

create table special_sessions (
    id bigserial primary key,
    date date not null,
    exchange text not null check (exchange in ('NSE', 'BSE')),
    segment text not null check (segment in ('fo', 'cm')),
    open time not null,
    close time not null,
    label text not null,
    source text not null,
    note text not null default '',
    entered_by uuid not null references users (id),
    entered_at timestamptz not null,
    check (open < close),
    unique (date, exchange, segment)
);

alter table runs add column special_sessions text not null default 'include'
    check (special_sessions in ('include', 'leave_out'));
alter table sweeps add column special_sessions text not null default 'include'
    check (special_sessions in ('include', 'leave_out'));
alter table run_adjustments add column special_sessions text not null default 'include'
    check (special_sessions in ('include', 'leave_out'));

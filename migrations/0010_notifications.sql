create table notifications (
    id uuid primary key,
    user_id uuid not null references users (id),
    kind text not null check (kind in ('run_shared', 'strategy_copied', 'share_stopped')),
    actor_id uuid not null references users (id),
    actor_username text not null,
    owner_username text not null,
    receiver_username text not null,
    subject_kind text not null check (subject_kind in ('run', 'strategy')),
    subject_id uuid not null,
    subject_name text not null,
    created_at timestamptz not null,
    read_at timestamptz null
);
create index notifications_by_reader on notifications (user_id, created_at desc, id desc);

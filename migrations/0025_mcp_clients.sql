create table mcp_clients (
    id uuid primary key,
    name text not null check (char_length(name) between 1 and 60),
    user_id uuid not null references users (id),
    client_id text not null check (char_length(client_id) between 1 and 200),
    created_by uuid not null references users (id),
    created_at timestamptz not null,
    last_used_at timestamptz null,
    last_address inet null,
    revoked_at timestamptz null,
    revoked_by uuid null references users (id)
);
create unique index mcp_clients_client_id on mcp_clients (client_id) where revoked_at is null;
create unique index mcp_clients_name on mcp_clients (lower(name)) where revoked_at is null;
create index audit_events_mcp on audit_events (target_id, at) where action = 'mcp_called';

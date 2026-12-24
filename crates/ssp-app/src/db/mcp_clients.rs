use crate::db::key_page::KeyPage;
use crate::db::page::Page;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct McpClientRow {
    pub id: Uuid,
    pub name: String,
    pub user_id: Uuid,
    pub client_id: String,
    pub created_by: Uuid,
    pub created_at: OffsetDateTime,
    pub last_used_at: Option<OffsetDateTime>,
    pub last_address: Option<String>,
    pub revoked_at: Option<OffsetDateTime>,
    pub revoked_by: Option<Uuid>,
}

#[derive(Debug, Clone, FromRow)]
pub struct McpClientItem {
    pub id: Uuid,
    pub name: String,
    pub user_id: Uuid,
    pub username: String,
    pub client_id: String,
    pub created_at: OffsetDateTime,
    pub created_by: Uuid,
    pub created_by_username: String,
    pub last_used_at: Option<OffsetDateTime>,
    pub last_address: Option<String>,
    pub calls_24h: i64,
    pub revoked_at: Option<OffsetDateTime>,
    pub refused_at: Option<OffsetDateTime>,
    pub refused_reason: Option<String>,
}

impl McpClientItem {
    pub fn page_key(&self) -> String {
        let rank = if self.revoked_at.is_none() { 0 } else { 1 };
        format!("{rank}.{}", self.id)
    }
}

pub fn valid_key(key: &str) -> bool {
    parse_key(key).is_some()
}

fn parse_key(key: &str) -> Option<(i32, Uuid)> {
    let (rank, id) = key.split_once('.')?;
    let rank = match rank {
        "0" => 0,
        "1" => 1,
        _ => return None,
    };
    Some((rank, id.parse().ok()?))
}

macro_rules! client_select {
    () => {
        "select id, name, user_id, client_id, created_by, created_at, last_used_at, \
         host(last_address) as last_address, revoked_at, revoked_by from mcp_clients "
    };
}

pub async fn newest_by_client_id<'e>(
    executor: impl PgExecutor<'e>,
    client_id: &str,
) -> sqlx::Result<Option<McpClientRow>> {
    sqlx::query_as(concat!(
        client_select!(),
        "where client_id = $1 order by (revoked_at is not null), revoked_at desc limit 1"
    ))
    .bind(client_id)
    .fetch_optional(executor)
    .await
}

pub async fn by_id<'e>(
    executor: impl PgExecutor<'e>,
    id: Uuid,
) -> sqlx::Result<Option<McpClientRow>> {
    sqlx::query_as(concat!(client_select!(), "where id = $1"))
        .bind(id)
        .fetch_optional(executor)
        .await
}

pub async fn active_count<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<i64> {
    sqlx::query_scalar("select count(*) from mcp_clients where revoked_at is null")
        .fetch_one(executor)
        .await
}

pub async fn list(
    pool: &PgPool,
    page: &KeyPage,
    now: OffsetDateTime,
) -> sqlx::Result<Page<McpClientItem>> {
    let after = page.after.as_deref().and_then(parse_key);
    let rows = sqlx::query_as(
        "select c.id, c.name, c.user_id, u.username, c.client_id, c.created_at, c.created_by, \
         b.username as created_by_username, c.last_used_at, host(c.last_address) as last_address, \
         (select count(*) from audit_events a where a.action = 'mcp_called' \
         and a.target_id = c.id::text and a.at > $3) as calls_24h, c.revoked_at, \
         r.at as refused_at, r.reason as refused_reason \
         from mcp_clients c join users u on u.id = c.user_id join users b on b.id = c.created_by \
         left join (select distinct on (a.target_id) a.target_id, a.at, \
         a.detail ->> 'reason' as reason from audit_events a where a.action = 'mcp_refused' \
         and a.target_kind = 'mcp_client' order by a.target_id, a.at desc) r \
         on r.target_id = c.id::text \
         where $1::int is null or (case when c.revoked_at is null then 0 else 1 end) > $1 \
         or ((case when c.revoked_at is null then 0 else 1 end) = $1 and c.id < $2) \
         order by (c.revoked_at is not null), c.id desc limit $4",
    )
    .bind(after.map(|(rank, _)| rank))
    .bind(after.map(|(_, id)| id))
    .bind(now - time::Duration::days(1))
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total = sqlx::query_scalar("select count(*) from mcp_clients")
        .fetch_one(pool)
        .await?;
    Ok(page.finish(rows, total, McpClientItem::page_key))
}

pub struct NewClient<'a> {
    pub name: &'a str,
    pub user_id: Uuid,
    pub client_id: &'a str,
    pub created_by: Uuid,
}

pub async fn insert(
    connection: &mut PgConnection,
    client: &NewClient<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<McpClientRow> {
    sqlx::query_as(
        "insert into mcp_clients (id, name, user_id, client_id, created_by, created_at) \
         values ($1, $2, $3, $4, $5, $6) returning id, name, user_id, client_id, created_by, \
         created_at, last_used_at, host(last_address) as last_address, revoked_at, revoked_by",
    )
    .bind(Uuid::now_v7())
    .bind(client.name)
    .bind(client.user_id)
    .bind(client.client_id)
    .bind(client.created_by)
    .bind(now)
    .fetch_one(connection)
    .await
}

pub async fn revoke(
    connection: &mut PgConnection,
    id: Uuid,
    by: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "update mcp_clients set revoked_at = $3, revoked_by = $2 \
         where id = $1 and revoked_at is null",
    )
    .bind(id)
    .bind(by)
    .bind(now)
    .execute(connection)
    .await?
    .rows_affected();
    Ok(changed == 1)
}

pub async fn used<'e>(
    executor: impl PgExecutor<'e>,
    id: Uuid,
    address: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update mcp_clients set last_used_at = $2, last_address = $3::inet where id = $1")
        .bind(id)
        .bind(now)
        .bind(address)
        .execute(executor)
        .await?;
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/db/mcp_clients.rs"]
mod tests;

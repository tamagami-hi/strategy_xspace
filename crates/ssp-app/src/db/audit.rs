use crate::db::key_page::KeyPage;
use crate::db::page::Page;
use serde_json::Value;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Default)]
pub struct AuditEvent<'a> {
    pub actor_id: Option<Uuid>,
    pub actor_username: Option<&'a str>,
    pub action: &'a str,
    pub target_kind: Option<&'a str>,
    pub target_id: Option<String>,
    pub access_email: Option<&'a str>,
    pub address: Option<&'a str>,
    pub detail: Option<Value>,
}

#[derive(Debug, FromRow)]
pub struct AuditRow {
    pub id: i64,
    pub at: OffsetDateTime,
    pub actor_id: Option<Uuid>,
    pub actor_username: Option<String>,
    pub action: String,
    pub target_kind: Option<String>,
    pub target_id: Option<String>,
    pub target_name: Option<String>,
    pub access_email: Option<String>,
    pub address: Option<String>,
    pub detail: Option<Value>,
}

pub struct Filter<'a> {
    pub action: Option<&'a str>,
    pub actor: Option<&'a str>,
}

pub async fn list(
    pool: &PgPool,
    page: &KeyPage,
    filter: Filter<'_>,
) -> sqlx::Result<Page<AuditRow>> {
    let after = page.after.as_deref().and_then(|id| id.parse::<i64>().ok());
    let rows = sqlx::query_as(
        "select id, at, actor_id, actor_username, action, target_kind, target_id, \
         case target_kind \
         when 'user' then (select username from users where id::text = target_id) \
         when 'strategy' then (select name from strategies where id::text = target_id \
         and removed_at is null) \
         when 'run' then (select name from runs where id::text = target_id) \
         when 'sweep' then (select nullif(run_fields ->> 'name', '') from sweeps \
         where id::text = target_id) \
         when 'job' then (select kind from jobs where id::text = target_id) \
         when 'brokerage_plan' then (select name from brokerage_plans \
         where id::text = target_id) \
         when 'mcp_client' then (select name from mcp_clients where id::text = target_id) \
         end as target_name, \
         access_email, host(address) as address, detail from audit_events \
         where ($1::bigint is null or id < $1) and ($2::text is null or action = $2) \
         and ($3::text is null or actor_username = $3) order by id desc limit $4",
    )
    .bind(after)
    .bind(filter.action)
    .bind(filter.actor)
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total = sqlx::query_scalar(
        "select count(*) from audit_events where ($1::text is null or action = $1) \
         and ($2::text is null or actor_username = $2)",
    )
    .bind(filter.action)
    .bind(filter.actor)
    .fetch_one(pool)
    .await?;
    Ok(page.finish(rows, total, |row: &AuditRow| row.id.to_string()))
}

pub async fn prune(pool: &PgPool, before: OffsetDateTime) -> sqlx::Result<u64> {
    Ok(sqlx::query("delete from audit_events where at < $1")
        .bind(before)
        .execute(pool)
        .await?
        .rows_affected())
}

pub async fn record(
    connection: &mut PgConnection,
    event: &AuditEvent<'_>,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into audit_events (at, actor_id, actor_username, action, target_kind, \
         target_id, access_email, address, detail) values ($1, $2, $3, $4, $5, $6, $7, $8::inet, $9)",
    )
    .bind(at)
    .bind(event.actor_id)
    .bind(event.actor_username)
    .bind(event.action)
    .bind(event.target_kind)
    .bind(&event.target_id)
    .bind(event.access_email)
    .bind(event.address)
    .bind(&event.detail)
    .execute(connection)
    .await?;
    Ok(())
}

use serde_json::Value;
use sqlx::PgConnection;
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

use crate::db::caller::Caller;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct SessionRow {
    pub id_hash: Vec<u8>,
    pub user_id: Uuid,
    pub csrf_token: String,
    pub expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
}

impl SessionRow {
    pub fn live_at(&self, now: OffsetDateTime) -> bool {
        self.revoked_at.is_none() && now < self.expires_at
    }
}

#[derive(Debug, Clone)]
pub struct NewSession<'a> {
    pub id_hash: &'a [u8],
    pub user_id: Uuid,
    pub csrf_token: &'a str,
    pub access_email: &'a str,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub user_agent: Option<&'a str>,
    pub address: Option<String>,
}

pub async fn create(pool: &PgPool, session: &NewSession<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "insert into sessions (id_hash, user_id, csrf_token, access_email, created_at, \
         last_seen_at, expires_at, user_agent, address) \
         values ($1, $2, $3, $4, $5, $5, $6, $7, $8::inet)",
    )
    .bind(session.id_hash)
    .bind(session.user_id)
    .bind(session.csrf_token)
    .bind(session.access_email)
    .bind(session.created_at)
    .bind(session.expires_at)
    .bind(session.user_agent)
    .bind(&session.address)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn by_hash(pool: &PgPool, id_hash: &[u8]) -> sqlx::Result<Option<SessionRow>> {
    sqlx::query_as(
        "select id_hash, user_id, csrf_token, expires_at, revoked_at from sessions \
         where id_hash = $1",
    )
    .bind(id_hash)
    .fetch_optional(pool)
    .await
}

pub async fn locked(
    connection: &mut PgConnection,
    caller: &Caller,
    id_hash: &[u8],
) -> sqlx::Result<Option<SessionRow>> {
    sqlx::query_as(
        "select id_hash, user_id, csrf_token, expires_at, revoked_at from sessions \
         where id_hash = $1 and user_id = $2 for share",
    )
    .bind(id_hash)
    .bind(caller.id)
    .fetch_optional(connection)
    .await
}

pub async fn seen(pool: &PgPool, id_hash: &[u8], at: OffsetDateTime) -> sqlx::Result<()> {
    sqlx::query("update sessions set last_seen_at = $2 where id_hash = $1")
        .bind(id_hash)
        .bind(at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn revoke(pool: &PgPool, id_hash: &[u8], at: OffsetDateTime) -> sqlx::Result<()> {
    sqlx::query("update sessions set revoked_at = $2 where id_hash = $1 and revoked_at is null")
        .bind(id_hash)
        .bind(at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn revoke_all_but(
    connection: &mut PgConnection,
    user_id: Uuid,
    keep: Option<&[u8]>,
    at: OffsetDateTime,
) -> sqlx::Result<u64> {
    let revoked = sqlx::query(
        "update sessions set revoked_at = $3 where user_id = $1 and revoked_at is null \
         and ($2::bytea is null or id_hash <> $2)",
    )
    .bind(user_id)
    .bind(keep)
    .bind(at)
    .execute(connection)
    .await?;
    Ok(revoked.rows_affected())
}

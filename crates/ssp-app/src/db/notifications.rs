use crate::db::page::{Cursor, Page, PageRequest};
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Party<'a> {
    pub id: Uuid,
    pub username: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notice<'a> {
    pub kind: &'a str,
    pub actor: Party<'a>,
    pub owner: Party<'a>,
    pub receiver: Party<'a>,
    pub subject_kind: &'a str,
    pub subject_id: Uuid,
    pub subject_name: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct NoticeRow {
    pub id: Uuid,
    pub kind: String,
    pub actor_id: Uuid,
    pub actor_username: String,
    pub owner_username: String,
    pub receiver_username: String,
    pub subject_kind: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub created_at: OffsetDateTime,
    pub read_at: Option<OffsetDateTime>,
}

pub async fn tell(
    connection: &mut PgConnection,
    reader: Uuid,
    notice: &Notice<'_>,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into notifications (id, user_id, kind, actor_id, actor_username, \
         owner_username, receiver_username, subject_kind, subject_id, subject_name, \
         created_at) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(Uuid::now_v7())
    .bind(reader)
    .bind(notice.kind)
    .bind(notice.actor.id)
    .bind(notice.actor.username)
    .bind(notice.owner.username)
    .bind(notice.receiver.username)
    .bind(notice.subject_kind)
    .bind(notice.subject_id)
    .bind(notice.subject_name)
    .bind(at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn tell_all_but_the_actor(
    connection: &mut PgConnection,
    notice: &Notice<'_>,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    let (actor, owner, receiver) = (notice.actor.id, notice.owner.id, notice.receiver.id);
    if receiver != actor {
        tell(connection, receiver, notice, at).await?;
    }
    if owner != actor && owner != receiver {
        tell(connection, owner, notice, at).await?;
    }
    Ok(())
}

pub async fn newest_first(
    pool: &PgPool,
    reader: Uuid,
    unread_only: bool,
    request: &PageRequest,
) -> sqlx::Result<Page<NoticeRow>> {
    let rows: Vec<NoticeRow> = sqlx::query_as(
        "select id, kind, actor_id, actor_username, owner_username, receiver_username, \
         subject_kind, subject_id, subject_name, created_at, read_at from notifications \
         where user_id = $1 and (not $2 or read_at is null) \
         and ($3::timestamptz is null or (created_at, id) < ($3, $4::uuid)) \
         order by created_at desc, id desc limit $5",
    )
    .bind(reader)
    .bind(unread_only)
    .bind(request.cursor.map(|cursor| cursor.at))
    .bind(request.cursor.map(|cursor| cursor.id))
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from notifications where user_id = $1 and (not $2 or read_at is null)",
    )
    .bind(reader)
    .bind(unread_only)
    .fetch_one(pool)
    .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    }))
}

pub async fn unread(pool: &PgPool, reader: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("select count(*) from notifications where user_id = $1 and read_at is null")
        .bind(reader)
        .fetch_one(pool)
        .await
}

pub async fn mark_read(
    pool: &PgPool,
    reader: Uuid,
    id: Uuid,
    at: OffsetDateTime,
) -> sqlx::Result<bool> {
    let found: Option<Uuid> = sqlx::query_scalar(
        "update notifications set read_at = coalesce(read_at, $3) \
         where id = $1 and user_id = $2 returning id",
    )
    .bind(id)
    .bind(reader)
    .bind(at)
    .fetch_optional(pool)
    .await?;
    Ok(found.is_some())
}

pub async fn mark_all_read(pool: &PgPool, reader: Uuid, at: OffsetDateTime) -> sqlx::Result<()> {
    sqlx::query("update notifications set read_at = $2 where user_id = $1 and read_at is null")
        .bind(reader)
        .bind(at)
        .execute(pool)
        .await?;
    Ok(())
}

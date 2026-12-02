use crate::db::page::{Cursor, Page, PageRequest};
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct GivenRow {
    pub row_id: Uuid,
    pub kind: String,
    pub subject_id: Uuid,
    pub subject_name: String,
    pub source_id: Option<Uuid>,
    pub source_name: Option<String>,
    pub source_version: Option<i32>,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub receiver_id: Uuid,
    pub receiver_username: String,
    pub created_at: OffsetDateTime,
}

macro_rules! given_rows {
    () => {
        "from (\
         select s.id as row_id, 'run' as kind, r.id as subject_id, r.name as subject_name, \
         null::uuid as source_id, null::text as source_name, null::int as source_version, \
         o.id as owner_id, o.username as owner_username, g.id as receiver_id, \
         g.username as receiver_username, s.created_at from shares s \
         join runs r on r.id = s.run_id join users o on o.id = s.owner_id \
         join users g on g.id = s.grantee_id \
         union all \
         select c.id, 'copy', c.id, c.name, c.copied_from_strategy_id, src.name, \
         c.copied_from_version, o.id, o.username, g.id, g.username, c.created_at \
         from strategies c \
         join strategy_versions v on v.strategy_id = c.id and v.version = 1 \
         join users o on o.id = v.created_by join users g on g.id = c.owner_id \
         left join strategies src on src.id = c.copied_from_strategy_id \
         and src.removed_at is null \
         where c.copied_from_strategy_id is not null and c.removed_at is null \
         and v.created_by <> c.owner_id) given \
         where ($1::uuid is null or owner_id = $1) \
         and ($2::uuid is null or owner_id = $2 or receiver_id = $2)"
    };
}

const LISTED: &str = concat!(
    "select * ",
    given_rows!(),
    " and ($3::timestamptz is null or (created_at, row_id) < ($3, $4::uuid)) \
     order by created_at desc, row_id desc limit $5"
);

const COUNTED: &str = concat!("select count(*) ", given_rows!());

async fn listed(
    pool: &PgPool,
    owner: Option<Uuid>,
    involving: Option<Uuid>,
    request: &PageRequest,
) -> sqlx::Result<Page<GivenRow>> {
    let rows: Vec<GivenRow> = sqlx::query_as(LISTED)
        .bind(owner)
        .bind(involving)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(COUNTED)
        .bind(owner)
        .bind(involving)
        .fetch_one(pool)
        .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.row_id,
    }))
}

pub async fn given_by(
    pool: &PgPool,
    owner: Uuid,
    request: &PageRequest,
) -> sqlx::Result<Page<GivenRow>> {
    listed(pool, Some(owner), None, request).await
}

pub async fn involving(
    pool: &PgPool,
    user: Option<Uuid>,
    request: &PageRequest,
) -> sqlx::Result<Page<GivenRow>> {
    listed(pool, None, user, request).await
}

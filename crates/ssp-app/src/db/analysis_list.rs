use crate::db::caller::Caller;
use crate::db::page::{Cursor, Page, PageRequest};
use sqlx::{FromRow, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct ListedAnalysis {
    pub id: Uuid,
    pub kind: String,
    pub status: String,
    pub subject_kind: String,
    pub subject_ids: Vec<Uuid>,
    pub subject_names: Vec<Option<String>>,
    pub adjustment_id: Option<Uuid>,
    pub owner_username: String,
    pub created_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
}

macro_rules! readable_by_caller {
    () => {
        " from analyses a join users o on o.id = a.owner_id where (a.owner_id = $1 \
         or (a.subject_kind in ('run', 'compare') and not exists (select 1 \
         from unnest(a.subject_ids) as subject(id) where not exists (select 1 \
         from shares s where s.run_id = subject.id and s.grantee_id = $1))))"
    };
}

macro_rules! subject_names {
    () => {
        "array(select case when a.subject_kind = 'sweep' then \
         (select coalesce(nullif(w.run_fields->>'name', ''), st.name || ', version ' || \
         w.strategy_version) from sweeps w join strategies st on st.id = w.strategy_id \
         where w.id = subject.id) else (select r.name from runs r where r.id = subject.id) end \
         from unnest(a.subject_ids) with ordinality as subject(id, place) \
         order by subject.place)"
    };
}

pub(crate) use subject_names;

const PAGE: &str = concat!(
    "select a.id, a.kind, a.status, a.subject_kind, a.subject_ids, ",
    subject_names!(),
    " as subject_names, a.adjustment_id, o.username as owner_username, \
     a.created_at, a.finished_at",
    readable_by_caller!(),
    " and ($2::timestamptz is null or (a.created_at, a.id) < ($2, $3::uuid)) \
     order by a.created_at desc, a.id desc limit $4"
);

pub async fn newest_first(
    pool: &PgPool,
    caller: &Caller,
    request: &PageRequest,
) -> sqlx::Result<Page<ListedAnalysis>> {
    let rows: Vec<ListedAnalysis> = sqlx::query_as(PAGE)
        .bind(caller.id)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(concat!("select count(*)", readable_by_caller!()))
        .bind(caller.id)
        .fetch_one(pool)
        .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    }))
}

use crate::db::analysis_list::subject_names;
use crate::db::page::{Cursor, Page, PageRequest};
use crate::jobs::queue::JobRow;
use serde::Deserialize;
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListOrder {
    #[default]
    Oldest,
    Newest,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct ListedJob {
    #[sqlx(flatten)]
    pub job: JobRow,
    pub subject_kind: Option<String>,
    pub subject_ids: Option<Vec<Uuid>>,
    pub subject_names: Vec<Option<String>>,
}

macro_rules! owned_jobs {
    () => {
        concat!(
            "select j.id, j.kind, j.target, j.status, j.last_reason, j.progress, j.error, \
             j.created_at, j.started_at, j.finished_at, a.subject_kind, a.subject_ids, ",
            subject_names!(),
            " as subject_names from jobs j left join analyses a \
             on j.kind in ('analysis', 'market_read') and a.id::text = j.target->>'analysis_id' \
             where j.owner_id = $1 and ($2::text[] is null or j.status = any($2)) \
             and ($3::timestamptz is null or "
        )
    };
}

const OLDEST_FIRST: &str = concat!(
    owned_jobs!(),
    "(j.created_at, j.id) > ($3, $4::uuid)) order by j.created_at, j.id limit $5"
);

const NEWEST_FIRST: &str = concat!(
    owned_jobs!(),
    "(j.created_at, j.id) < ($3, $4::uuid)) order by j.created_at desc, j.id desc limit $5"
);

pub async fn owned(
    pool: &PgPool,
    owner: Uuid,
    statuses: Option<&[String]>,
    order: ListOrder,
    request: &PageRequest,
) -> sqlx::Result<Page<ListedJob>> {
    let query = match order {
        ListOrder::Oldest => OLDEST_FIRST,
        ListOrder::Newest => NEWEST_FIRST,
    };
    let rows: Vec<ListedJob> = sqlx::query_as(query)
        .bind(owner)
        .bind(statuses)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from jobs where owner_id = $1 \
         and ($2::text[] is null or status = any($2))",
    )
    .bind(owner)
    .bind(statuses)
    .fetch_one(pool)
    .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.job.created_at,
        id: row.job.id,
    }))
}

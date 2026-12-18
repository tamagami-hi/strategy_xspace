use crate::db::analysis_list::subject_names;
use crate::db::page::{Cursor, Page, PageError, PageRequest};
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
    Finished,
}

impl ListOrder {
    fn tag(self) -> &'static str {
        match self {
            Self::Oldest => "",
            Self::Newest => "newest.",
            Self::Finished => "finished.",
        }
    }

    fn query(self) -> &'static str {
        match self {
            Self::Oldest => OLDEST_FIRST,
            Self::Newest => NEWEST_FIRST,
            Self::Finished => FINISHED_FIRST,
        }
    }

    fn cursor_of(self, job: &JobRow) -> Cursor {
        let at = match self {
            Self::Finished => job.finished_at.unwrap_or(job.created_at),
            Self::Oldest | Self::Newest => job.created_at,
        };
        Cursor { at, id: job.id }
    }
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct ListedJob {
    #[sqlx(flatten)]
    pub job: JobRow,
    pub analysis_kind: Option<String>,
    pub subject_kind: Option<String>,
    pub subject_ids: Option<Vec<Uuid>>,
    pub subject_names: Vec<Option<String>>,
}

macro_rules! owned_jobs {
    () => {
        concat!(
            "select j.id, j.kind, j.target, j.status, j.last_reason, j.progress, j.error, \
             j.created_at, j.started_at, j.finished_at, a.kind as analysis_kind, \
             a.subject_kind, a.subject_ids, ",
            subject_names!(),
            " as subject_names from jobs j left join analyses a \
             on a.id = case when j.kind in ('analysis', 'market_read') \
             then (j.target->>'analysis_id')::uuid end and a.owner_id = j.owner_id \
             where j.owner_id = $1 and ($2::text[] is null or j.status = any($2)) "
        )
    };
}

const OLDEST_FIRST: &str = concat!(
    owned_jobs!(),
    "and ($3::timestamptz is null or (j.created_at, j.id) > ($3, $4::uuid)) \
     order by j.created_at, j.id limit $5"
);

const NEWEST_FIRST: &str = concat!(
    owned_jobs!(),
    "and ($3::timestamptz is null or (j.created_at, j.id) < ($3, $4::uuid)) \
     order by j.created_at desc, j.id desc limit $5"
);

const FINISHED_FIRST: &str = concat!(
    owned_jobs!(),
    "and j.finished_at is not null \
     and ($3::timestamptz is null or (j.finished_at, j.id) < ($3, $4::uuid)) \
     order by j.finished_at desc, j.id desc limit $5"
);

pub fn untagged(order: ListOrder, cursor: Option<&str>) -> Result<Option<String>, PageError> {
    let Some(text) = cursor else {
        return Ok(None);
    };
    let rest = text.strip_prefix(order.tag()).ok_or(PageError::Cursor)?;
    match rest.contains('.') {
        true => Err(PageError::Cursor),
        false => Ok(Some(rest.to_string())),
    }
}

fn tagged<T>(order: ListOrder, page: Page<T>) -> Page<T> {
    Page {
        next_cursor: page
            .next_cursor
            .map(|cursor| format!("{}{cursor}", order.tag())),
        ..page
    }
}

pub async fn owned(
    pool: &PgPool,
    owner: Uuid,
    statuses: Option<&[String]>,
    order: ListOrder,
    request: &PageRequest,
) -> sqlx::Result<Page<ListedJob>> {
    let rows: Vec<ListedJob> = sqlx::query_as(order.query())
        .bind(owner)
        .bind(statuses)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from jobs where owner_id = $1 \
         and ($2::text[] is null or status = any($2)) \
         and (not $3 or finished_at is not null)",
    )
    .bind(owner)
    .bind(statuses)
    .bind(order == ListOrder::Finished)
    .fetch_one(pool)
    .await?;
    let page = Page::from_rows(rows, request, total, |row| order.cursor_of(&row.job));
    Ok(tagged(order, page))
}

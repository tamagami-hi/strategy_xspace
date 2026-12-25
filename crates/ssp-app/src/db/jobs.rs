use crate::db::page::{Cursor, Page, PageRequest};
use crate::jobs::queue::{JobRow, Kind};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct EveryJob {
    #[sqlx(flatten)]
    pub job: JobRow,
    pub owner_id: Option<Uuid>,
    pub owner_username: Option<String>,
    pub name: Option<String>,
    pub analysis_kind: Option<String>,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct Ended {
    pub status: String,
    pub error: Option<String>,
    pub finished_at: OffsetDateTime,
    pub summary: Option<Json<Value>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filter<'a> {
    pub status: Option<&'a str>,
    pub owner: Option<Uuid>,
}

const EVERY: &str = "select j.id, j.kind, j.target, j.status, j.last_reason, j.progress, j.error, \
    j.created_at, j.started_at, j.finished_at, j.owner_id, u.username as owner_username, \
    coalesce(r.name, nullif(s.run_fields->>'name', ''), ar.name) as name, \
    a.kind as analysis_kind \
    from jobs j \
    left join users u on u.id = j.owner_id \
    left join runs r on j.kind = 'builder_run' and r.id::text = j.target->>'run_id' \
    left join sweeps s on j.kind in ('sweep', 'walk_forward') and s.id::text = j.target->>'sweep_id' \
    left join analyses a on j.kind in ('analysis', 'market_read') and a.id::text = j.target->>'analysis_id' \
    left join runs ar on a.subject_kind = 'run' and ar.id = a.subject_ids[1]";

pub async fn last_ended(pool: &PgPool, kind: Kind) -> sqlx::Result<Option<Ended>> {
    sqlx::query_as(
        "select status, error, finished_at, progress as summary from jobs \
         where kind = $1 and finished_at is not null order by finished_at desc, id desc limit 1",
    )
    .bind(kind.name())
    .fetch_optional(pool)
    .await
}

pub async fn last_done(pool: &PgPool, kind: Kind) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "select id from jobs where kind = $1 and status = 'done' \
         order by finished_at desc, id desc limit 1",
    )
    .bind(kind.name())
    .fetch_optional(pool)
    .await
}

pub async fn progress_of(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<Value>> {
    let progress: Option<Option<Value>> =
        sqlx::query_scalar("select progress from jobs where id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    Ok(progress.flatten())
}

const FILTERED: &str =
    "($1::text is null or j.status = $1) and ($2::uuid is null or j.owner_id = $2)";

pub async fn every(
    pool: &PgPool,
    filter: Filter<'_>,
    request: &PageRequest,
) -> sqlx::Result<Page<EveryJob>> {
    let (after_at, after_id) = request.after();
    let rows: Vec<EveryJob> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EVERY} where {FILTERED} and (j.created_at, j.id) > ($3, $4) \
         order by j.created_at, j.id limit $5"
    )))
    .bind(filter.status)
    .bind(filter.owner)
    .bind(after_at)
    .bind(after_id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "select count(*) from jobs j where {FILTERED}"
    )))
    .bind(filter.status)
    .bind(filter.owner)
    .fetch_one(pool)
    .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.job.created_at,
        id: row.job.id,
    }))
}

pub async fn locked(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<EveryJob>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{EVERY} where j.id = $1 for update of j"
    )))
    .bind(id)
    .fetch_optional(connection)
    .await
}

pub async fn cancel_unstarted(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<JobRow> {
    sqlx::query_as(
        "update jobs set status = 'cancelled', cancel_requested = true, finished_at = $2, \
         claimed_by = null, lease_until = null \
         where id = $1 returning id, kind, target, status, last_reason, progress, error, \
         created_at, started_at, finished_at",
    )
    .bind(id)
    .bind(now)
    .fetch_one(connection)
    .await
}

pub async fn ask_to_stop(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update jobs set cancel_requested = true where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

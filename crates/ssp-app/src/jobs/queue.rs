use crate::db::page::{Cursor, Page, PageRequest};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub const CHANNEL: &str = "ssp_jobs";
pub const LEASE: Duration = Duration::seconds(60);
pub const RENEW_EVERY: Duration = Duration::seconds(20);
pub const CLAIM_LOCK: i64 = 0x5350_4a4f_4253;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    BuilderRun,
    Sweep,
    WalkForward,
    Analysis,
    Transcode,
    RegistryCheck,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::BuilderRun,
        Self::Sweep,
        Self::WalkForward,
        Self::Analysis,
        Self::Transcode,
        Self::RegistryCheck,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::BuilderRun => "builder_run",
            Self::Sweep => "sweep",
            Self::WalkForward => "walk_forward",
            Self::Analysis => "analysis",
            Self::Transcode => "transcode",
            Self::RegistryCheck => "registry_check",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub kind: String,
    pub target: Json<Value>,
    pub status: String,
    pub last_reason: Option<String>,
    pub progress: Option<Json<Value>>,
    pub error: Option<String>,
    pub created_at: OffsetDateTime,
}

macro_rules! job_columns {
    () => {
        "id, kind, target, status, last_reason, progress, error, created_at"
    };
}

pub async fn enqueue(
    connection: &mut PgConnection,
    owner: Option<Uuid>,
    kind: Kind,
    target: &Value,
    now: OffsetDateTime,
) -> sqlx::Result<JobRow> {
    let job = sqlx::query_as(concat!(
        "insert into jobs (id, owner_id, kind, target, status, created_at) \
         values ($1, $2, $3, $4, 'queued', $5) returning ",
        job_columns!()
    ))
    .bind(Uuid::now_v7())
    .bind(owner)
    .bind(kind.name())
    .bind(target)
    .bind(now)
    .fetch_one(&mut *connection)
    .await?;
    sqlx::query("select pg_notify($1, $2)")
        .bind(CHANNEL)
        .bind(kind.name())
        .execute(connection)
        .await?;
    Ok(job)
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<JobRow>> {
    sqlx::query_as(concat!(
        "select ",
        job_columns!(),
        " from jobs where id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn release_lapsed<'e>(
    executor: impl PgExecutor<'e>,
    now: OffsetDateTime,
) -> sqlx::Result<Vec<JobRow>> {
    sqlx::query_as(concat!(
        "update jobs set attempts = attempts + 1, claimed_by = null, lease_until = null, \
         last_reason = 'lease_lapsed', \
         status = case when attempts + 1 >= max_attempts then 'failed' else 'queued' end, \
         error = case when attempts + 1 >= max_attempts \
                 then 'its lease lapsed on each of ' || max_attempts || ' attempts' end, \
         finished_at = case when attempts + 1 >= max_attempts then $1 end \
         where status in ('claimed', 'running') and lease_until < $1 returning ",
        job_columns!()
    ))
    .bind(now)
    .fetch_all(executor)
    .await
}

const CLAIM: &str = "with limit_of as (
    select (select (value #>> '{}')::int from settings where key = 'max_builder_jobs')
               as builder_jobs,
           (select (value #>> '{}')::int from settings where key = 'max_jobs_per_user')
               as jobs_per_user,
           (select (value #>> '{}')::int from settings where key = 'max_analysis_jobs')
               as analysis_jobs
), busy as (
    select kind, owner_id from jobs where status in ('claimed', 'running')
)

select j.id from jobs j, limit_of l
where j.status = 'queued' and j.kind = any($1)
  and case
    when j.kind in ('builder_run', 'sweep', 'walk_forward') then
        (select count(*) from busy where kind in ('builder_run', 'sweep', 'walk_forward'))
            < l.builder_jobs
        and (select count(*) from busy where kind in ('builder_run', 'sweep', 'walk_forward')
             and owner_id = j.owner_id) < l.jobs_per_user
        and not exists (select 1 from jobs r where r.kind = 'registry_check'
                        and r.status in ('queued', 'claimed', 'running'))
    when j.kind = 'analysis' then
        (select count(*) from busy where kind = 'analysis') < l.analysis_jobs
    else (select count(*) from busy where kind in ('transcode', 'registry_check')) < 1
  end

order by j.priority desc, j.created_at, j.id

for update of j skip locked

limit 1";

pub async fn claim(
    pool: &PgPool,
    kinds: &[Kind],
    worker: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<JobRow>> {
    let names: Vec<&str> = kinds.iter().map(|kind| kind.name()).collect();
    if names.is_empty() {
        return Ok(None);
    }
    let mut transaction = pool.begin().await?;
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(CLAIM_LOCK)
        .execute(&mut *transaction)
        .await?;
    let Some(id): Option<Uuid> = sqlx::query_scalar(CLAIM)
        .bind(&names)
        .fetch_optional(&mut *transaction)
        .await?
    else {
        transaction.commit().await?;
        return Ok(None);
    };
    let job = sqlx::query_as(concat!(
        "update jobs set status = 'claimed', claimed_by = $2, lease_until = $3, \
         started_at = coalesce(started_at, $4) where id = $1 returning ",
        job_columns!()
    ))
    .bind(id)
    .bind(worker)
    .bind(now + LEASE)
    .bind(now)
    .fetch_one(&mut *transaction)
    .await?;
    transaction.commit().await?;
    Ok(Some(job))
}

pub async fn mark_running<'e>(
    executor: impl PgExecutor<'e>,
    id: Uuid,
    worker: &str,
) -> sqlx::Result<bool> {
    let marked = sqlx::query(
        "update jobs set status = 'running' where id = $1 and claimed_by = $2 \
         and status = 'claimed'",
    )
    .bind(id)
    .bind(worker)
    .execute(executor)
    .await?;
    Ok(marked.rows_affected() == 1)
}

pub async fn renew(
    pool: &PgPool,
    id: Uuid,
    worker: &str,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let renewed = sqlx::query(
        "update jobs set lease_until = $3 where id = $1 and claimed_by = $2 \
         and status in ('claimed', 'running')",
    )
    .bind(id)
    .bind(worker)
    .bind(now + LEASE)
    .execute(pool)
    .await?;
    Ok(renewed.rows_affected() == 1)
}

pub async fn cancel_requested(pool: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("select coalesce((select cancel_requested from jobs where id = $1), true)")
        .bind(id)
        .fetch_one(pool)
        .await
}

pub async fn finish(
    connection: &mut PgConnection,
    id: Uuid,
    worker: &str,
    status: &str,
    error: Option<&str>,
    progress: Option<&Value>,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let finished = sqlx::query(
        "update jobs set status = $3, error = $4, finished_at = $5, lease_until = null, \
         progress = coalesce($6, progress) \
         where id = $1 and claimed_by = $2 and status in ('claimed', 'running')",
    )
    .bind(id)
    .bind(worker)
    .bind(status)
    .bind(error)
    .bind(now)
    .bind(progress)
    .execute(connection)
    .await?;
    Ok(finished.rows_affected() == 1)
}

pub async fn requeue<'e>(
    executor: impl PgExecutor<'e>,
    id: Uuid,
    worker: &str,
    reason: Option<&str>,
) -> sqlx::Result<bool> {
    let requeued = sqlx::query(
        "update jobs set status = 'queued', claimed_by = null, lease_until = null, \
         last_reason = coalesce($3, last_reason), \
         requeues = requeues + case when $3 = 'requeued_at_open' then 1 else 0 end \
         where id = $1 and claimed_by = $2 and status in ('claimed', 'running')",
    )
    .bind(id)
    .bind(worker)
    .bind(reason)
    .execute(executor)
    .await?;
    Ok(requeued.rows_affected() == 1)
}

pub async fn queued_count(pool: &PgPool, owner: Option<Uuid>) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "select count(*) from jobs where status = 'queued' \
         and ($1::uuid is null or owner_id = $1)",
    )
    .bind(owner)
    .fetch_one(pool)
    .await
}

pub async fn owned(
    pool: &PgPool,
    owner: Uuid,
    status: Option<&str>,
    request: &PageRequest,
) -> sqlx::Result<Page<JobRow>> {
    let (after_at, after_id) = request.after();
    let rows: Vec<JobRow> = sqlx::query_as(concat!(
        "select ",
        job_columns!(),
        " from jobs where owner_id = $1 and ($2::text is null or status = $2) \
         and (created_at, id) > ($3, $4) order by created_at, id limit $5"
    ))
    .bind(owner)
    .bind(status)
    .bind(after_at)
    .bind(after_id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from jobs where owner_id = $1 and ($2::text is null or status = $2)",
    )
    .bind(owner)
    .bind(status)
    .fetch_one(pool)
    .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    }))
}

pub async fn changed_since(
    pool: &PgPool,
    owner: Uuid,
    since: OffsetDateTime,
) -> sqlx::Result<Vec<JobRow>> {
    sqlx::query_as(concat!(
        "select ",
        job_columns!(),
        " from jobs where owner_id = $1 and (status in ('queued', 'claimed', 'running') \
         or finished_at >= $2) order by created_at, id"
    ))
    .bind(owner)
    .bind(since)
    .fetch_all(pool)
    .await
}

pub async fn for_run(pool: &PgPool, run: Uuid) -> sqlx::Result<Option<JobRow>> {
    sqlx::query_as(concat!(
        "select ",
        job_columns!(),
        " from jobs where kind = 'builder_run' and target->>'run_id' = $1 \
         order by created_at desc, id desc limit 1"
    ))
    .bind(run.to_string())
    .fetch_optional(pool)
    .await
}

pub async fn ahead_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "select count(*) from jobs j, jobs me where me.id = $1 and j.status = 'queued' \
         and j.kind in ('builder_run', 'sweep', 'walk_forward') \
         and (j.priority > me.priority or (j.priority = me.priority \
         and (j.created_at, j.id) < (me.created_at, me.id)))",
    )
    .bind(id)
    .fetch_one(connection)
    .await
}

pub async fn last_done(pool: &PgPool, kind: Kind) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar("select max(finished_at) from jobs where kind = $1 and status = 'done'")
        .bind(kind.name())
        .fetch_one(pool)
        .await
}

pub async fn has_pending(pool: &PgPool, kind: Kind) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from jobs where kind = $1 \
         and status in ('queued', 'claimed', 'running'))",
    )
    .bind(kind.name())
    .fetch_one(pool)
    .await
}

pub async fn set_progress(pool: &PgPool, id: Uuid, progress: &Value) -> sqlx::Result<()> {
    sqlx::query("update jobs set progress = $2 where id = $1")
        .bind(id)
        .bind(progress)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn has_queued(pool: &PgPool, kind: Kind) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from jobs where kind = $1 and status = 'queued')")
        .bind(kind.name())
        .fetch_one(pool)
        .await
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/queue.rs"]
mod tests;

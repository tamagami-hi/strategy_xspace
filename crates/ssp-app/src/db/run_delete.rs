use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    NotFound,
    Conflict(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Trial {
    pub id: Uuid,
    pub daily_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Comparison {
    pub id: Uuid,
    pub output_path: String,
}

#[derive(FromRow)]
struct Held {
    status: String,
    sweep_id: Option<Uuid>,
    spent: bool,
    cited: bool,
    analysing: bool,
}

const HELD: &str = "select r.status, r.sweep_id, \
    exists (select 1 from holdouts h where h.spent_run_id = r.id) as spent, \
    exists (select 1 from analyses a where r.id = any(a.subject_ids) \
            and a.subject_kind = 'compare' and a.owner_id <> r.owner_id) as cited, \
    exists (select 1 from analyses a join jobs j on j.kind in ('analysis', 'market_read') \
            and j.target->>'analysis_id' = a.id::text \
            where r.id = any(a.subject_ids) and j.status in ('claimed', 'running')) as analysing \
    from runs r where r.id = $1 and r.owner_id = $2 and r.kind = 'run' for update of r";

const WAITING: &str = "select j.id from jobs j join analyses a \
    on a.id::text = j.target->>'analysis_id' join runs r on r.id = any(a.subject_ids) \
    where r.id = $1 and r.owner_id = $2 and j.kind in ('analysis', 'market_read') \
    and j.status = 'queued' order by j.id for update of j";

pub async fn lock_jobs(connection: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(WAITING)
        .bind(id)
        .bind(owner)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn check(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
) -> sqlx::Result<Result<(), Refusal>> {
    let held: Option<Held> = sqlx::query_as(HELD)
        .bind(id)
        .bind(owner)
        .fetch_optional(connection)
        .await?;
    let Some(held) = held else {
        return Ok(Err(Refusal::NotFound));
    };
    let refused = if matches!(held.status.as_str(), "queued" | "running") {
        Some("the run has not ended: cancel it first")
    } else if held.sweep_id.is_some() {
        Some("a sweep cites this run: delete the sweep")
    } else if held.spent {
        Some("this run is its strategy's hold-out spend")
    } else if held.cited {
        Some("another user's comparison cites this run: it goes when they delete their own run")
    } else if held.analysing {
        Some("the run's analysis is running: wait for it")
    } else {
        None
    };
    Ok(refused.map_or(Ok(()), |problem| Err(Refusal::Conflict(problem))))
}

pub async fn trials_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Trial>> {
    sqlx::query_as("select id, daily_path from trial_ledger where run_id = $1 order by id")
        .bind(id)
        .fetch_all(connection)
        .await
}

pub async fn move_trial(
    connection: &mut PgConnection,
    trial: Uuid,
    daily_path: &str,
) -> sqlx::Result<()> {
    sqlx::query("update trial_ledger set daily_path = $2 where id = $1")
        .bind(trial)
        .bind(daily_path)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn remove(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Vec<Comparison>> {
    sqlx::query(
        "update jobs set status = 'cancelled', finished_at = $2, last_reason = 'run_deleted' \
         where kind in ('analysis', 'market_read') and status = 'queued' \
         and target->>'analysis_id' in \
         (select a.id::text from analyses a where $1 = any(a.subject_ids))",
    )
    .bind(id)
    .bind(now)
    .execute(&mut *connection)
    .await?;
    let comparisons = sqlx::query_as(
        "with gone as (delete from analyses where $1 = any(subject_ids) \
         returning id, subject_kind, output_path) \
         select id, output_path from gone where subject_kind = 'compare'",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query("delete from runs where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(comparisons)
}

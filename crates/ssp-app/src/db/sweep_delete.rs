use crate::db::run_delete::{Comparison, Refusal, Trial};
use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(FromRow)]
struct Held {
    status: String,
    analysing: bool,
    spent: bool,
}

const HELD: &str = "select s.status, \
    exists (select 1 from analyses a join jobs j on j.kind in ('analysis', 'market_read') \
            and j.target->>'analysis_id' = a.id::text where a.subject_ids && \
            (array[s.id] || array(select r.id from runs r where r.sweep_id = s.id)) \
            and j.status in ('claimed', 'running')) as analysing, \
    exists (select 1 from holdouts h join runs r on r.id = h.spent_run_id \
            where r.sweep_id = s.id) as spent \
    from sweeps s where s.id = $1 and s.owner_id = $2 for update of s";

const WAITING: &str = "select j.id from jobs j join analyses a \
    on a.id::text = j.target->>'analysis_id' join sweeps s on a.subject_ids && \
    (array[s.id] || array(select r.id from runs r where r.sweep_id = s.id)) \
    where s.id = $1 and s.owner_id = $2 and j.kind in ('analysis', 'market_read') \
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
        Some("the sweep has not ended: cancel it first")
    } else if held.spent {
        Some("a trial of this sweep is its strategy's hold-out spend")
    } else if held.analysing {
        Some("the sweep's analysis is running: wait for it")
    } else {
        None
    };
    Ok(refused.map_or(Ok(()), |problem| Err(Refusal::Conflict(problem))))
}

pub async fn trials_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Trial>> {
    sqlx::query_as("select id, daily_path from trial_ledger where sweep_id = $1 order by id")
        .bind(id)
        .fetch_all(connection)
        .await
}

pub async fn trial_runs(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("select id from runs where sweep_id = $1")
        .bind(id)
        .fetch_all(connection)
        .await
}

pub async fn remove(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Vec<Comparison>> {
    sqlx::query(
        "update jobs set status = 'cancelled', finished_at = $2, last_reason = 'sweep_deleted' \
         where kind in ('analysis', 'market_read') and status = 'queued' \
         and target->>'analysis_id' in \
         (select a.id::text from analyses a where a.subject_ids && \
          (array[$1] || array(select r.id from runs r where r.sweep_id = $1)))",
    )
    .bind(id)
    .bind(now)
    .execute(&mut *connection)
    .await?;
    let comparisons = sqlx::query_as(
        "with gone as (delete from analyses where subject_ids && \
         (array[$1] || array(select r.id from runs r where r.sweep_id = $1)) \
         returning id, subject_kind, output_path) \
         select id, output_path from gone where subject_kind = 'compare'",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query("delete from sweeps where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(comparisons)
}

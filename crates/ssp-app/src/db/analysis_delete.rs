use crate::db::run_delete::Refusal;
use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct Gone {
    pub subject_kind: String,
    pub kind: String,
    pub output_path: String,
    pub results_bytes: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, FromRow)]
pub struct Others {
    pub any: bool,
    pub going: bool,
}

const JOBS: &str = "select j.id from jobs j join analyses a \
    on a.id::text = j.target->>'analysis_id' where a.id = $1 and a.owner_id = $2 \
    and j.kind in ('analysis', 'market_read') and j.status in ('queued', 'claimed', 'running') \
    order by j.id for update of j";

const HELD: &str = "select a.subject_kind, a.kind, a.output_path, a.results_bytes \
    from analyses a where a.id = $1 and a.owner_id = $2 for update of a";

const OTHERS: &str = "select exists (select 1 from analyses where output_path = $1) as any, \
    exists (select 1 from analyses a join jobs j on j.target->>'analysis_id' = a.id::text \
            where a.output_path = $1 and j.kind in ('analysis', 'market_read') \
            and j.status in ('claimed', 'running')) as going";

pub async fn remove(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Result<Gone, Refusal>> {
    sqlx::query(JOBS)
        .bind(id)
        .bind(owner)
        .execute(&mut *connection)
        .await?;
    let held: Option<Gone> = sqlx::query_as(HELD)
        .bind(id)
        .bind(owner)
        .fetch_optional(&mut *connection)
        .await?;
    let Some(held) = held else {
        return Ok(Err(Refusal::NotFound));
    };
    if !cancelled(connection, id, now).await? {
        let problem = "the analysis is running: wait for it";
        return Ok(Err(Refusal::Conflict(problem)));
    }
    sqlx::query("update run_adjustments set analysis_id = null where analysis_id = $1")
        .bind(id)
        .execute(&mut *connection)
        .await?;
    sqlx::query("delete from analyses where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(Ok(held))
}

async fn cancelled(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    sqlx::query(
        "update jobs set status = 'cancelled', finished_at = $2, \
         last_reason = 'analysis_deleted' where kind in ('analysis', 'market_read') \
         and status = 'queued' and target->>'analysis_id' = $1",
    )
    .bind(id.to_string())
    .bind(now)
    .execute(&mut *connection)
    .await?;
    sqlx::query_scalar(
        "select not exists (select 1 from jobs where kind in ('analysis', 'market_read') \
         and status in ('claimed', 'running') and target->>'analysis_id' = $1)",
    )
    .bind(id.to_string())
    .fetch_one(connection)
    .await
}

pub async fn others_at(connection: &mut PgConnection, output_path: &str) -> sqlx::Result<Others> {
    sqlx::query_as(OTHERS)
        .bind(output_path)
        .fetch_one(connection)
        .await
}

pub async fn nothing_counted(connection: &mut PgConnection, output_path: &str) -> sqlx::Result<()> {
    sqlx::query(
        "update analyses set results_bytes = 0 where output_path = $1 and results_bytes > 0",
    )
    .bind(output_path)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn counted_by(
    connection: &mut PgConnection,
    output_path: &str,
    analysis: Uuid,
    bytes: i64,
) -> sqlx::Result<()> {
    sqlx::query("update analyses set results_bytes = $3 where output_path = $1 and id = $2")
        .bind(output_path)
        .bind(analysis)
        .bind(bytes)
        .execute(connection)
        .await?;
    Ok(())
}

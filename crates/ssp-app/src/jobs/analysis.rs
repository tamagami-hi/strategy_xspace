use crate::db::analyses::{self, Intent};
use crate::db::settings::{self, admission};
use crate::jobs::queue::{self, JobRow, Kind};
use crate::jobs::storage;
use aws_lc_rs::digest::{SHA256, digest};
use serde_json::json;
use sqlx::{Connection, PgConnection, PgPool};
use std::path::Path;
use time::OffsetDateTime;
use uuid::Uuid;

pub const FULL: &str = "full";
pub const BASE: &str = "base";
pub const FAILED: &str = "failed";
const ENDED: [&str; 2] = [FAILED, "cancelled"];

pub fn analysis_of(row: &JobRow) -> Option<Uuid> {
    if row.kind != Kind::Analysis.name() && row.kind != Kind::MarketRead.name() {
        return None;
    }
    row.target.0.get("analysis_id")?.as_str()?.parse().ok()
}

async fn stored(
    connection: &mut PgConnection,
    data: Option<&Path>,
    analysis: Uuid,
    status: &str,
) -> sqlx::Result<Option<i64>> {
    let Some(data) = data.filter(|_| ENDED.contains(&status)) else {
        return Ok(None);
    };
    let output = analyses::output_path(connection, analysis).await?;
    Ok(output.and_then(|path| storage::output_bytes(&data.join(path))))
}

pub async fn mirror(
    connection: &mut PgConnection,
    data: Option<&Path>,
    analysis: Uuid,
    job: &JobRow,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    ended(
        connection,
        data,
        analysis,
        &job.status,
        job.error.as_deref(),
        now,
    )
    .await
}

pub async fn ended(
    connection: &mut PgConnection,
    data: Option<&Path>,
    analysis: Uuid,
    status: &str,
    error: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let failed = status == FAILED;
    let summary = failed.then(|| json!({ "error": error }));
    let bytes = stored(connection, data, analysis, status).await?;
    sqlx::query(
        "update analyses set status = $2, summary = coalesce($3, summary), finished_at = $4, \
         results_bytes = coalesce($5, results_bytes) where id = $1",
    )
    .bind(analysis)
    .bind(status)
    .bind(summary)
    .bind(failed.then_some(now))
    .bind(bytes)
    .execute(connection)
    .await?;
    Ok(())
}

pub fn seed(run: Uuid, adjustment: Option<Uuid>, analysis: &str) -> u64 {
    let view = adjustment.map_or(BASE.to_string(), |id| id.to_string());
    let hashed = digest(&SHA256, format!("{run}/{view}/{analysis}").as_bytes());
    let mut first = [0u8; 8];
    first.copy_from_slice(&hashed.as_ref()[..8]);
    u64::from_be_bytes(first)
}

pub async fn queue_full(
    connection: &mut PgConnection,
    run: Uuid,
    adjustment: Option<Uuid>,
    output_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let mut transaction = connection.begin().await?;
    settings::lock(&mut transaction).await?;
    let intent = match analyses::full(&mut transaction, run, adjustment).await? {
        Some(intent) => Some(intent),
        None => {
            let seed = seed(run, adjustment, FULL).to_string();
            analyses::register_full(&mut transaction, run, adjustment, output_path, &seed, now)
                .await?
        }
    };
    let queued = match intent {
        Some(intent) => {
            let job = if adjustment.is_some() {
                queue_intent(&mut transaction, &intent, now).await?
            } else {
                defer_intent(&mut transaction, &intent, now).await?
            };
            job.map(|job| (intent.id, job))
        }
        None => None,
    };
    transaction.commit().await?;
    Ok(queued)
}

pub async fn queue_sweep(
    connection: &mut PgConnection,
    sweep: Uuid,
    owner: Uuid,
    output_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let seed = seed(sweep, None, FULL).to_string();
    let intent =
        analyses::register_sweep(connection, sweep, owner, output_path, &seed, now).await?;
    defer_intent(connection, &intent, now).await?;
    Ok(())
}

async fn queue_intent(
    connection: &mut PgConnection,
    intent: &Intent,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Uuid>> {
    if let Some(job) = analyses::job(connection, intent).await? {
        return Ok(Some(job));
    }
    if intent.status != "queued" {
        return Ok(None);
    }
    let Some(quota) = admission::quota_of(connection, intent.owner_id).await? else {
        return Ok(None);
    };
    let snapshot = admission::snapshot(connection, intent.owner_id, quota, now).await?;
    if admission::check(&snapshot, now).is_err() {
        return Ok(None);
    }
    let target = json!({ "analysis_id": intent.id });
    let job = queue::enqueue(
        connection,
        Some(intent.owner_id),
        Kind::Analysis,
        &target,
        now,
    )
    .await?;
    Ok(Some(job.id))
}

async fn defer_intent(
    connection: &mut PgConnection,
    intent: &Intent,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Uuid>> {
    let mut attempt = connection.begin().await?;
    match queue_intent(&mut attempt, intent, now).await {
        Ok(job) => {
            attempt.commit().await?;
            Ok(job)
        }
        Err(error) => {
            attempt.rollback().await?;
            tracing::warn!(analysis_id = %intent.id, "analysis: follow-up deferred for retry: {error}");
            Ok(None)
        }
    }
}

pub async fn resume_full(pool: &PgPool, now: OffsetDateTime) -> sqlx::Result<()> {
    let mut transaction = pool.begin().await?;
    settings::lock(&mut transaction).await?;
    for intent in analyses::pending(&mut transaction).await? {
        defer_intent(&mut transaction, &intent, now).await?;
    }
    transaction.commit().await
}

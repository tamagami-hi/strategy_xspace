use crate::db::analyses::{self, Automatic, Intent};
use crate::db::settings::{self, admission};
use crate::jobs::market_read::{folder_name, reads_market};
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
    output_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let mut transaction = connection.begin().await?;
    settings::lock(&mut transaction).await?;
    let found = analyses::full(&mut transaction, run).await?;
    let wanted = Automatic {
        run,
        adjustment: None,
        kind: FULL,
        output_path,
    };
    let queued = follow_up(&mut transaction, found, &wanted, now).await?;
    transaction.commit().await?;
    Ok(queued)
}

pub async fn queue_admitted(
    connection: &mut PgConnection,
    run: Uuid,
    adjustment: Uuid,
    output_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Uuid>> {
    let wanted = Automatic {
        run,
        adjustment: Some(adjustment),
        kind: FULL,
        output_path,
    };
    let Some(intent) = registered(connection, &wanted, now).await? else {
        return Ok(None);
    };
    enqueue_intent(connection, &intent, now).await?;
    Ok(Some(intent.id))
}

pub async fn queue_read(
    connection: &mut PgConnection,
    kind: &str,
    run: Uuid,
    adjustment: Option<Uuid>,
    view_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let mut attempt = connection.begin().await?;
    match register_read(&mut attempt, kind, run, adjustment, view_path, now).await {
        Ok(queued) => {
            attempt.commit().await?;
            Ok(queued)
        }
        Err(error) => {
            attempt.rollback().await?;
            tracing::warn!(run_id = %run, "analysis: the automatic {kind} was not registered, so the result offers it: {error}");
            Ok(None)
        }
    }
}

async fn register_read(
    transaction: &mut PgConnection,
    kind: &str,
    run: Uuid,
    adjustment: Option<Uuid>,
    view_path: &str,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    settings::lock(transaction).await?;
    if analyses::of_kind(transaction, kind, run, adjustment)
        .await?
        .is_some()
    {
        return Ok(None);
    }
    let output_path = folder_name(view_path, kind);
    let wanted = Automatic {
        run,
        adjustment,
        kind,
        output_path: &output_path,
    };
    follow_up(transaction, None, &wanted, now).await
}

async fn registered(
    connection: &mut PgConnection,
    wanted: &Automatic<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Intent>> {
    let seed = seed(wanted.run, wanted.adjustment, wanted.kind).to_string();
    analyses::register(connection, wanted, &seed, now).await
}

async fn follow_up(
    connection: &mut PgConnection,
    found: Option<Intent>,
    wanted: &Automatic<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<Option<(Uuid, Uuid)>> {
    let intent = match found {
        Some(intent) => Some(intent),
        None => registered(connection, wanted, now).await?,
    };
    let Some(intent) = intent else {
        return Ok(None);
    };
    let job = match wanted.adjustment {
        Some(_) => queue_intent(connection, &intent, now).await?,
        None => defer_intent(connection, &intent, now).await?,
    };
    Ok(job.map(|job| (intent.id, job)))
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
    enqueue_intent(connection, intent, now).await.map(Some)
}

async fn enqueue_intent(
    connection: &mut PgConnection,
    intent: &Intent,
    now: OffsetDateTime,
) -> sqlx::Result<Uuid> {
    let target = json!({ "analysis_id": intent.id });
    let kind = match reads_market(&intent.kind) {
        true => Kind::MarketRead,
        false => Kind::Analysis,
    };
    let job = queue::enqueue(connection, Some(intent.owner_id), kind, &target, now).await?;
    Ok(job.id)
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
